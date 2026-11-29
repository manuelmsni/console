//! La copia de seguridad en la carpeta oculta de la app en Google Drive
//! (`appDataFolder`): el usuario no la ve entre sus ficheros y la app no puede
//! ver nada más de su Drive.
//!
//! - Conectar: se abre la página de Google en el navegador y la app espera la
//!   vuelta en un puerto local (`127.0.0.1`), con PKCE (ver `domain::google_oauth`).
//! - Se guarda solo la credencial de larga duración ("refresh token"), cifrada
//!   como el resto de datos, en `google_drive.json`. Con ella se pide un permiso
//!   de una hora cada vez que hace falta. No entra en la copia de seguridad.
//! - El identificador de la app en Google se pone al compilar
//!   (`CONSOLE_GOOGLE_CLIENT_ID` y `CONSOLE_GOOGLE_CLIENT_SECRET`): en un
//!   programa de escritorio no es secreto (Google lo sabe y por eso pide PKCE),
//!   pero así no está en el repositorio público.

use std::io::{ErrorKind, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use chacha20poly1305::aead::rand_core::RngCore;
use chacha20poly1305::aead::OsRng;
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::data_folder::{remove_if_exists, DataFile, DataFolder};
use crate::application::ports::{CloudAccount, CloudBackupInfo, CloudBackupStorage, WebBrowser};
use crate::domain::google_oauth::{
    authorization_url, base64_url, code_challenge, code_from_redirect, multipart_related_body, AuthorizationRequest,
    RedirectOutcome, REVOKE_ENDPOINT, TOKEN_ENDPOINT,
};
use crate::i18n::{tr, tr_args};

const CREDENTIALS_FILE_NAME: &str = "google_drive.json";
const BACKUP_FILE_NAME: &str = "console-settings.backup";
const FILES_ENDPOINT: &str = "https://www.googleapis.com/drive/v3/files";
const UPLOAD_ENDPOINT: &str = "https://www.googleapis.com/upload/drive/v3/files";
const ABOUT_ENDPOINT: &str = "https://www.googleapis.com/drive/v3/about";
/// Lo que se espera a que el usuario conteste en el navegador.
const TIME_TO_ANSWER: Duration = Duration::from_secs(10 * 60);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(60);
/// La copia ocupa unos KB; esto es solo un tope de seguridad.
const MAXIMUM_DOWNLOAD_BYTES: u64 = 16 * 1024 * 1024;
const MAXIMUM_REQUEST_BYTES: usize = 16 * 1024;

/// El identificador de la app en Google Cloud ("aplicación de escritorio").
#[derive(Clone)]
pub struct GoogleClient {
    pub id: String,
    pub secret: String,
}

impl GoogleClient {
    /// `None` si este programa se compiló sin él: entonces no se ofrece la copia en Google Drive.
    pub fn from_build() -> Option<Self> {
        let id = option_env!("CONSOLE_GOOGLE_CLIENT_ID").filter(|id| !id.trim().is_empty())?;
        let secret = option_env!("CONSOLE_GOOGLE_CLIENT_SECRET").filter(|secret| !secret.trim().is_empty())?;
        Some(Self { id: id.trim().to_string(), secret: secret.trim().to_string() })
    }
}

/// `google_drive.json`.
#[derive(Clone, Serialize, Deserialize)]
struct StoredConnection {
    version: u32,
    refresh_token: String,
    #[serde(default)]
    email: Option<String>,
}

struct AccessToken {
    token: String,
    valid_until: Instant,
}

pub struct GoogleDriveBackup {
    client: GoogleClient,
    credentials_file: DataFile,
    browser: Arc<dyn WebBrowser + Send + Sync>,
    agent: ureq::Agent,
    connection: Mutex<Option<StoredConnection>>,
    access: Mutex<Option<AccessToken>>,
}

impl GoogleDriveBackup {
    /// Lee la conexión guardada, si la hay (no va por internet).
    pub fn new(client: GoogleClient, data: &DataFolder, browser: Arc<dyn WebBrowser + Send + Sync>, app_version: &str) -> Self {
        let credentials_file = data.file(CREDENTIALS_FILE_NAME);
        // Si no se puede leer, es como no estar conectado: se puede volver a conectar.
        let connection = credentials_file
            .read_if_exists()
            .ok()
            .flatten()
            .and_then(|json| serde_json::from_str::<StoredConnection>(&json).ok());
        let agent = ureq::AgentBuilder::new().user_agent(&format!("console/{app_version}")).timeout(REQUEST_TIMEOUT).build();
        Self { client, credentials_file, browser, agent, connection: Mutex::new(connection), access: Mutex::new(None) }
    }

    fn remember(&self, connection: StoredConnection) -> Result<(), String> {
        let json = serde_json::to_string_pretty(&connection).map_err(|error| error.to_string())?;
        self.credentials_file.write_atomically(&json)?;
        *lock(&self.connection) = Some(connection);
        Ok(())
    }

    fn forget(&self) -> Result<(), String> {
        *lock(&self.connection) = None;
        *lock(&self.access) = None;
        remove_if_exists(self.credentials_file.path())
    }

    /// Un permiso de acceso válido, pidiendo uno nuevo si el anterior caduca ya.
    fn access_token(&self) -> Result<String, String> {
        if let Some(access) = lock(&self.access).as_ref() {
            if access.valid_until > Instant::now() + Duration::from_secs(60) {
                return Ok(access.token.clone());
            }
        }
        let refresh_token = lock(&self.connection).as_ref().map(|connection| connection.refresh_token.clone());
        let refresh_token = refresh_token.ok_or_else(|| tr("backup.error.not_connected"))?;
        let tokens = self.request_tokens(&[("grant_type", "refresh_token"), ("refresh_token", &refresh_token)])?;
        Ok(self.keep_access_token(&tokens))
    }

    fn keep_access_token(&self, tokens: &TokenResponse) -> String {
        let valid_for = Duration::from_secs(tokens.expires_in.unwrap_or(3600));
        *lock(&self.access) = Some(AccessToken { token: tokens.access_token.clone(), valid_until: Instant::now() + valid_for });
        tokens.access_token.clone()
    }

    fn request_tokens(&self, parameters: &[(&str, &str)]) -> Result<TokenResponse, String> {
        let mut form = vec![("client_id", self.client.id.as_str()), ("client_secret", self.client.secret.as_str())];
        form.extend_from_slice(parameters);
        match self.agent.post(TOKEN_ENDPOINT).send_form(&form) {
            Ok(response) => json_of(response),
            // La credencial ya no vale (retirada desde la cuenta de Google, o
            // caducada): se olvida, y hay que volver a conectar.
            Err(ureq::Error::Status(status @ (400 | 401), response)) => {
                let body = response.into_string().unwrap_or_default();
                if error_code(&body).as_deref() == Some("invalid_grant") {
                    let _ = self.forget();
                    return Err(tr("backup.error.connection_expired"));
                }
                Err(google_status_error(status, &body))
            }
            Err(error) => Err(google_error(error)),
        }
    }

    fn authorized(&self, request: ureq::Request) -> Result<ureq::Request, String> {
        Ok(request.set("Authorization", &format!("Bearer {}", self.access_token()?)))
    }

    fn fetch_email(&self) -> Result<Option<String>, String> {
        let request = self.authorized(self.agent.get(ABOUT_ENDPOINT).query("fields", "user(emailAddress)"))?;
        let about: About = json_of(request.call().map_err(google_error)?)?;
        Ok(about.user.and_then(|user| user.email_address))
    }

    /// La copia guardada (su identificador en Drive y lo que se sabe de ella), si hay.
    fn find_backup(&self) -> Result<Option<DriveFile>, String> {
        let request = self.authorized(
            self.agent
                .get(FILES_ENDPOINT)
                .query("spaces", "appDataFolder")
                .query("q", &format!("name = '{BACKUP_FILE_NAME}'"))
                .query("orderBy", "modifiedTime desc")
                .query("fields", "files(id,appProperties)"),
        )?;
        let list: FileList = json_of(request.call().map_err(google_error)?)?;
        Ok(list.files.into_iter().next())
    }
}

impl CloudBackupStorage for GoogleDriveBackup {
    fn account(&self) -> Option<CloudAccount> {
        lock(&self.connection).as_ref().map(|connection| CloudAccount { email: connection.email.clone() })
    }

    fn connect(&self, cancelled: &AtomicBool) -> Result<CloudAccount, String> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).map_err(|error| tr_args("backup.error.local_port", &[("error", &error)]))?;
        let port = listener.local_addr().map_err(|error| tr_args("backup.error.local_port", &[("error", &error)]))?.port();
        let redirect_uri = format!("http://127.0.0.1:{port}");
        let verifier = base64_url(&random_bytes::<32>());
        let state = base64_url(&random_bytes::<16>());
        let url = authorization_url(&AuthorizationRequest {
            client_id: &self.client.id,
            redirect_uri: &redirect_uri,
            state: &state,
            code_challenge: &code_challenge(&verifier),
        });
        self.browser.open(&url)?;

        let code = wait_for_code(&listener, &state, cancelled)?;
        let tokens = self.request_tokens(&[
            ("grant_type", "authorization_code"),
            ("code", &code),
            ("code_verifier", &verifier),
            ("redirect_uri", &redirect_uri),
        ])?;
        let refresh_token = tokens.refresh_token.clone().ok_or_else(|| tr("backup.error.no_lasting_permission"))?;
        self.keep_access_token(&tokens);
        self.remember(StoredConnection { version: 1, refresh_token: refresh_token.clone(), email: None })?;
        // Solo para mostrarlo: si no se consigue, la conexión vale igual.
        let email = self.fetch_email().ok().flatten();
        self.remember(StoredConnection { version: 1, refresh_token, email: email.clone() })?;
        Ok(CloudAccount { email })
    }

    /// Retirar el permiso en Google es un favor: si falla (sin internet), se
    /// olvida igual aquí, y siempre se puede quitar desde la cuenta de Google.
    fn disconnect(&self) -> Result<(), String> {
        let refresh_token = lock(&self.connection).as_ref().map(|connection| connection.refresh_token.clone());
        if let Some(token) = refresh_token {
            let _ = self.agent.post(REVOKE_ENDPOINT).send_form(&[("token", &token)]);
        }
        self.forget()
    }

    fn latest_backup(&self) -> Result<Option<CloudBackupInfo>, String> {
        Ok(self.find_backup()?.map(|file| {
            let property = |name: &str| file.app_properties.as_ref().and_then(|properties| properties.get(name)).cloned().unwrap_or_default();
            CloudBackupInfo { created: property("created"), app_version: property("app_version") }
        }))
    }

    fn upload(&self, contents: &[u8], info: &CloudBackupInfo) -> Result<(), String> {
        let properties = json!({ "created": info.created, "app_version": info.app_version });
        let (request, metadata) = match self.find_backup()? {
            Some(existing) => (
                self.agent.request("PATCH", &format!("{UPLOAD_ENDPOINT}/{}", existing.id)),
                json!({ "appProperties": properties }),
            ),
            None => (
                self.agent.post(UPLOAD_ENDPOINT),
                json!({ "name": BACKUP_FILE_NAME, "parents": ["appDataFolder"], "appProperties": properties }),
            ),
        };
        let boundary = boundary_not_in(contents);
        let body = multipart_related_body(&boundary, &metadata.to_string(), contents);
        self.authorized(request.query("uploadType", "multipart").query("fields", "id"))?
            .set("Content-Type", &format!("multipart/related; boundary={boundary}"))
            .send_bytes(&body)
            .map_err(google_error)?;
        Ok(())
    }

    fn download(&self) -> Result<Option<Vec<u8>>, String> {
        let Some(file) = self.find_backup()? else { return Ok(None) };
        let response = self.authorized(self.agent.get(&format!("{FILES_ENDPOINT}/{}", file.id)).query("alt", "media"))?.call().map_err(google_error)?;
        let mut contents = Vec::new();
        response
            .into_reader()
            .take(MAXIMUM_DOWNLOAD_BYTES)
            .read_to_end(&mut contents)
            .map_err(|error| tr_args("backup.error.network", &[("error", &error)]))?;
        Ok(Some(contents))
    }
}

#[derive(Deserialize)]
struct TokenResponse {
    access_token: String,
    #[serde(default)]
    expires_in: Option<u64>,
    #[serde(default)]
    refresh_token: Option<String>,
}

#[derive(Deserialize)]
struct About {
    #[serde(default)]
    user: Option<AboutUser>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AboutUser {
    #[serde(default)]
    email_address: Option<String>,
}

#[derive(Deserialize)]
struct FileList {
    #[serde(default)]
    files: Vec<DriveFile>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct DriveFile {
    id: String,
    #[serde(default)]
    app_properties: Option<std::collections::HashMap<String, String>>,
}

/// Espera en el puerto local a que el navegador vuelva de la página de Google.
fn wait_for_code(listener: &TcpListener, state: &str, cancelled: &AtomicBool) -> Result<String, String> {
    listener.set_nonblocking(true).map_err(|error| tr_args("backup.error.local_port", &[("error", &error)]))?;
    let deadline = Instant::now() + TIME_TO_ANSWER;
    loop {
        if cancelled.load(Ordering::Relaxed) {
            return Err(tr("backup.error.connect_cancelled"));
        }
        if Instant::now() > deadline {
            return Err(tr("backup.error.connect_timed_out"));
        }
        match listener.accept() {
            Ok((stream, _)) => match answer_browser(stream, state) {
                RedirectOutcome::Code(code) => return Ok(code),
                RedirectOutcome::Refused(_) => return Err(tr("backup.error.connect_refused")),
                // Otra petición (el icono de la página...): se sigue esperando.
                RedirectOutcome::Unrelated | RedirectOutcome::WrongState => {}
            },
            Err(error) if error.kind() == ErrorKind::WouldBlock => thread::sleep(Duration::from_millis(100)),
            Err(error) => return Err(tr_args("backup.error.local_port", &[("error", &error)])),
        }
    }
}

/// Lee la petición del navegador y le contesta con una página que dice si ya
/// puede volver a la app.
fn answer_browser(mut stream: TcpStream, state: &str) -> RedirectOutcome {
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let mut request = Vec::new();
    let mut buffer = [0u8; 2048];
    while request.len() < MAXIMUM_REQUEST_BYTES && !request.windows(4).any(|end| end == b"\r\n\r\n") {
        match stream.read(&mut buffer) {
            Ok(0) | Err(_) => break,
            Ok(read) => request.extend_from_slice(&buffer[..read]),
        }
    }
    let request = String::from_utf8_lossy(&request);
    let outcome = code_from_redirect(request.lines().next().unwrap_or_default(), state);
    let response = match &outcome {
        RedirectOutcome::Code(_) => page("200 OK", &tr("backup.browser.connected_title"), &tr("backup.browser.connected")),
        RedirectOutcome::Refused(_) | RedirectOutcome::WrongState => {
            page("200 OK", &tr("backup.browser.refused_title"), &tr("backup.browser.refused"))
        }
        RedirectOutcome::Unrelated => "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_string(),
    };
    let _ = stream.write_all(response.as_bytes());
    outcome
}

fn page(status: &str, title: &str, text: &str) -> String {
    let body = format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><title>{title}</title></head>\
         <body style=\"font-family:system-ui,sans-serif;max-width:32em;margin:4em auto;padding:0 1em\">\
         <h1>{title}</h1><p>{text}</p></body></html>",
        title = escape_html(title),
        text = escape_html(text),
    );
    format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
}

fn escape_html(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Un separador al azar que no aparezca en el contenido.
fn boundary_not_in(contents: &[u8]) -> String {
    loop {
        let boundary = format!("console-{}", hex(&random_bytes::<16>()));
        if !contents.windows(boundary.len()).any(|part| part == boundary.as_bytes()) {
            return boundary;
        }
    }
}

fn random_bytes<const SIZE: usize>() -> [u8; SIZE] {
    let mut bytes = [0u8; SIZE];
    OsRng.fill_bytes(&mut bytes);
    bytes
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn json_of<T: serde::de::DeserializeOwned>(response: ureq::Response) -> Result<T, String> {
    let text = response.into_string().map_err(|error| tr_args("backup.error.network", &[("error", &error)]))?;
    serde_json::from_str(&text).map_err(|error| tr_args("backup.error.network", &[("error", &error)]))
}

/// El código de error de una respuesta de Google (`{"error": "invalid_grant"}`).
fn error_code(body: &str) -> Option<String> {
    let body: serde_json::Value = serde_json::from_str(body).ok()?;
    body.get("error")?.as_str().map(str::to_string)
}

/// Un error de Google, con lo que explica la respuesta si lo dice.
fn google_error(error: ureq::Error) -> String {
    match error {
        ureq::Error::Status(status, response) => google_status_error(status, &response.into_string().unwrap_or_default()),
        ureq::Error::Transport(transport) => tr_args("backup.error.network", &[("error", &transport)]),
    }
}

fn google_status_error(status: u16, body: &str) -> String {
    let body: Option<serde_json::Value> = serde_json::from_str(body).ok();
    let message = body
        .as_ref()
        .and_then(|body| {
            body.pointer("/error/message")
                .or_else(|| body.get("error_description"))
                .or_else(|| body.get("error"))
                .and_then(serde_json::Value::as_str)
        })
        .unwrap_or_default()
        .to_string();
    tr_args("backup.error.google", &[("status", &status), ("message", &message)])
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpStream;

    #[test]
    fn the_browser_gets_a_page_and_the_app_gets_the_code() {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let address = listener.local_addr().unwrap();
        let browser = thread::spawn(move || {
            let mut favicon = TcpStream::connect(address).unwrap();
            favicon.write_all(b"GET /favicon.ico HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
            let mut answer = String::new();
            favicon.read_to_string(&mut answer).unwrap();
            assert!(answer.starts_with("HTTP/1.1 404"));

            let mut redirect = TcpStream::connect(address).unwrap();
            redirect.write_all(b"GET /?state=abc&code=4%2Fxyz HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
            let mut answer = String::new();
            redirect.read_to_string(&mut answer).unwrap();
            answer
        });

        let code = wait_for_code(&listener, "abc", &AtomicBool::new(false)).unwrap();

        assert_eq!(code, "4/xyz");
        let page = browser.join().unwrap();
        assert!(page.starts_with("HTTP/1.1 200 OK") && page.contains("<h1>"));
    }

    #[test]
    fn waiting_can_be_cancelled() {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        assert!(wait_for_code(&listener, "abc", &AtomicBool::new(true)).is_err());
    }

    #[test]
    fn the_boundary_never_appears_in_the_contents() {
        let boundary = boundary_not_in(b"console-");
        assert!(boundary.starts_with("console-") && boundary.len() > "console-".len());
    }

    #[test]
    fn html_is_escaped() {
        assert_eq!(escape_html("<a href=\"x\">&</a>"), "&lt;a href=&quot;x&quot;&gt;&amp;&lt;/a&gt;");
    }
}
