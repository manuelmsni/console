//! Las reglas del inicio de sesión con Google para programas de escritorio
//! (OAuth 2.0 con PKCE y vuelta a un puerto local), sin red ni navegador:
//!
//! 1. La app abre en el navegador la página de Google con `authorization_url`.
//! 2. El usuario acepta y Google lleva el navegador a `http://127.0.0.1:<puerto>/?code=...`,
//!    donde la app escucha; `code_from_redirect` saca el código de esa petición.
//! 3. La app cambia el código por las credenciales, demostrando con el
//!    `verifier` que es la misma que empezó (PKCE): aunque otro programa viera
//!    el código, no le serviría.

use sha2::{Digest, Sha256};

pub const AUTHORIZATION_ENDPOINT: &str = "https://accounts.google.com/o/oauth2/v2/auth";
pub const TOKEN_ENDPOINT: &str = "https://oauth2.googleapis.com/token";
pub const REVOKE_ENDPOINT: &str = "https://oauth2.googleapis.com/revoke";
/// Solo la carpeta oculta de la app en el Drive del usuario: no puede ver ni
/// tocar ningún otro fichero suyo.
pub const DRIVE_APP_DATA_SCOPE: &str = "https://www.googleapis.com/auth/drive.appdata";

/// Lo que la app pone en la página de Google al empezar.
pub struct AuthorizationRequest<'a> {
    pub client_id: &'a str,
    pub redirect_uri: &'a str,
    /// Para reconocer que la vuelta es de esta petición y no de otra.
    pub state: &'a str,
    pub code_challenge: &'a str,
}

pub fn authorization_url(request: &AuthorizationRequest) -> String {
    let parameters = [
        ("client_id", request.client_id),
        ("redirect_uri", request.redirect_uri),
        ("response_type", "code"),
        ("scope", DRIVE_APP_DATA_SCOPE),
        ("code_challenge", request.code_challenge),
        ("code_challenge_method", "S256"),
        ("state", request.state),
        // Para poder seguir usándola sin volver a preguntar (credencial de larga duración).
        ("access_type", "offline"),
        ("prompt", "consent"),
    ];
    format!("{AUTHORIZATION_ENDPOINT}?{}", query_string(&parameters))
}

/// `clave=valor&...`, cada parte codificada para ir en una URL.
pub fn query_string(parameters: &[(&str, &str)]) -> String {
    parameters.iter().map(|(name, value)| format!("{}={}", percent_encode(name), percent_encode(value))).collect::<Vec<_>>().join("&")
}

/// Deja tal cual solo letras, números y `-._~`; el resto va como `%XX`.
pub fn percent_encode(text: &str) -> String {
    text.bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => (byte as char).to_string(),
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

/// Lo contrario de `percent_encode` (y `+` como espacio, como en los formularios).
pub fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        let escaped = bytes
            .get(index + 1..index + 3)
            .filter(|_| bytes[index] == b'%')
            .and_then(|hex| std::str::from_utf8(hex).ok())
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        match (escaped, bytes[index]) {
            (Some(byte), _) => {
                decoded.push(byte);
                index += 3;
                continue;
            }
            (None, b'+') => decoded.push(b' '),
            (None, byte) => decoded.push(byte),
        }
        index += 1;
    }
    String::from_utf8_lossy(&decoded).into_owned()
}

/// Base64 para URLs, sin `=` al final (lo que piden PKCE y OAuth).
pub fn base64_url(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut encoded = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let group = chunk.iter().enumerate().fold(0u32, |group, (position, &byte)| group | (byte as u32) << (16 - 8 * position));
        let characters = chunk.len() + 1;
        for position in 0..characters {
            encoded.push(ALPHABET[(group >> (18 - 6 * position) & 0x3f) as usize] as char);
        }
    }
    encoded
}

/// El reto que va en la página de Google: el resumen SHA-256 del `verifier`.
pub fn code_challenge(verifier: &str) -> String {
    base64_url(&Sha256::digest(verifier.as_bytes()))
}

#[derive(Debug, PartialEq, Eq)]
pub enum RedirectOutcome {
    /// El usuario aceptó: el código para pedir las credenciales.
    Code(String),
    /// El usuario no aceptó (o Google dio otro error).
    Refused(String),
    /// Una petición que no es la vuelta de Google (el icono de la página, por ejemplo).
    Unrelated,
    /// Trae un `state` que no es el nuestro: no se acepta.
    WrongState,
}

/// Mira la primera línea de la petición que llega al puerto local
/// (`GET /?state=...&code=... HTTP/1.1`).
pub fn code_from_redirect(request_line: &str, expected_state: &str) -> RedirectOutcome {
    let mut parts = request_line.split_whitespace();
    let (Some("GET"), Some(target)) = (parts.next(), parts.next()) else { return RedirectOutcome::Unrelated };
    let Some((path, query)) = target.split_once('?') else { return RedirectOutcome::Unrelated };
    if path != "/" {
        return RedirectOutcome::Unrelated;
    }
    let parameter = |wanted: &str| {
        query.split('&').filter_map(|pair| pair.split_once('=')).find(|(name, _)| *name == wanted).map(|(_, value)| percent_decode(value))
    };
    let (code, error) = (parameter("code"), parameter("error"));
    if code.is_none() && error.is_none() {
        return RedirectOutcome::Unrelated;
    }
    if parameter("state").as_deref() != Some(expected_state) {
        return RedirectOutcome::WrongState;
    }
    match (code, error) {
        (Some(code), None) if !code.is_empty() => RedirectOutcome::Code(code),
        (_, Some(error)) => RedirectOutcome::Refused(error),
        _ => RedirectOutcome::Refused(String::new()),
    }
}

/// Cuerpo `multipart/related` de Google Drive: primero los datos del fichero
/// (JSON) y luego su contenido. `boundary` no debe aparecer en el contenido.
pub fn multipart_related_body(boundary: &str, metadata_json: &str, contents: &[u8]) -> Vec<u8> {
    let mut body = format!(
        "--{boundary}\r\nContent-Type: application/json; charset=UTF-8\r\n\r\n{metadata_json}\r\n--{boundary}\r\nContent-Type: application/octet-stream\r\n\r\n"
    )
    .into_bytes();
    body.extend_from_slice(contents);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    body
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_url_matches_the_standard_examples() {
        assert_eq!(base64_url(b""), "");
        assert_eq!(base64_url(b"f"), "Zg");
        assert_eq!(base64_url(b"fo"), "Zm8");
        assert_eq!(base64_url(b"foo"), "Zm9v");
        assert_eq!(base64_url(b"foobar"), "Zm9vYmFy");
        assert_eq!(base64_url(&[0xfb, 0xff]), "-_8");
    }

    #[test]
    fn the_challenge_is_the_one_of_the_pkce_example() {
        // RFC 7636, apéndice B.
        assert_eq!(code_challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"), "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
    }

    #[test]
    fn percent_encoding_goes_and_comes_back() {
        let text = "http://127.0.0.1:5000/ a+b ñ";
        assert_eq!(percent_encode("a b/ñ"), "a%20b%2F%C3%B1");
        assert_eq!(percent_decode(&percent_encode(text)), text);
        assert_eq!(percent_decode("a+b%2"), "a b%2");
    }

    #[test]
    fn the_authorization_url_asks_only_for_the_app_folder() {
        let url = authorization_url(&AuthorizationRequest {
            client_id: "id.apps.googleusercontent.com",
            redirect_uri: "http://127.0.0.1:5000",
            state: "abc",
            code_challenge: "reto",
        });
        assert!(url.starts_with("https://accounts.google.com/o/oauth2/v2/auth?client_id=id.apps.googleusercontent.com&"));
        assert!(url.contains("&redirect_uri=http%3A%2F%2F127.0.0.1%3A5000&"));
        assert!(url.contains("&scope=https%3A%2F%2Fwww.googleapis.com%2Fauth%2Fdrive.appdata&"));
        assert!(url.contains("&code_challenge=reto&code_challenge_method=S256&state=abc&"));
    }

    #[test]
    fn the_code_comes_from_the_redirect_with_our_state() {
        assert_eq!(code_from_redirect("GET /?state=abc&code=4%2F0Ab HTTP/1.1", "abc"), RedirectOutcome::Code("4/0Ab".to_string()));
        assert_eq!(code_from_redirect("GET /?error=access_denied&state=abc HTTP/1.1", "abc"), RedirectOutcome::Refused("access_denied".to_string()));
        assert_eq!(code_from_redirect("GET /?state=otro&code=x HTTP/1.1", "abc"), RedirectOutcome::WrongState);
        assert_eq!(code_from_redirect("GET /?code=x HTTP/1.1", "abc"), RedirectOutcome::WrongState);
        assert_eq!(code_from_redirect("GET /favicon.ico HTTP/1.1", "abc"), RedirectOutcome::Unrelated);
        assert_eq!(code_from_redirect("POST /?code=x&state=abc HTTP/1.1", "abc"), RedirectOutcome::Unrelated);
        assert_eq!(code_from_redirect("", "abc"), RedirectOutcome::Unrelated);
    }

    #[test]
    fn the_multipart_body_has_both_parts() {
        let body = multipart_related_body("limite", "{\"name\":\"copia\"}", b"\x00\x01");
        let expected = b"--limite\r\nContent-Type: application/json; charset=UTF-8\r\n\r\n{\"name\":\"copia\"}\r\n--limite\r\nContent-Type: application/octet-stream\r\n\r\n\x00\x01\r\n--limite--\r\n";
        assert_eq!(body, expected.to_vec());
    }
}
