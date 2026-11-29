//! Claves y conexiones con el cliente OpenSSH del sistema. Es igual en todos;
//! lo que cambia (el agente, cómo lanzar un programa sin ventana) lo pone el
//! módulo `openssh_system` de cada plataforma.

use std::fs;
use std::path::{Path, PathBuf};

use super::openssh_system as system;
use crate::application::ports::SshTools;
use crate::domain::ssh::{hosts_in_ssh_config, LoginCheck, SshAgentStatus, SshDestination, SshKeyInfo, SshKeyName};

/// Segundos que se espera a que el servidor conteste al comprobar la conexión.
const CONNECTION_CHECK_TIMEOUT_SECONDS: u32 = 6;

pub struct OpenSshTools {
    ssh_folder: PathBuf,
}

impl OpenSshTools {
    /// Usa la carpeta `.ssh` del usuario, la en la que `ssh` busca las claves.
    pub fn for_current_user() -> Self {
        let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("."));
        Self { ssh_folder: home.join(".ssh") }
    }

    fn private_key_path(&self, name: &SshKeyName) -> PathBuf {
        self.ssh_folder.join(name.as_str())
    }
}

impl SshTools for OpenSshTools {
    fn list_keys(&self) -> Result<Vec<SshKeyInfo>, String> {
        let entries = match fs::read_dir(&self.ssh_folder) {
            Ok(entries) => entries,
            // Sin carpeta .ssh simplemente no hay claves todavía.
            Err(_) => return Ok(Vec::new()),
        };
        let keys_in_agent = public_keys_loaded_in_agent();
        let mut keys: Vec<SshKeyInfo> = entries
            .filter_map(Result::ok)
            .filter_map(|entry| key_info_from_public_file(&entry.path(), &keys_in_agent))
            .collect();
        keys.sort_by(|first, second| first.name.as_str().cmp(second.name.as_str()));
        Ok(keys)
    }

    fn private_key_file(&self, name: &SshKeyName) -> String {
        self.private_key_path(name).display().to_string()
    }

    fn public_key_file(&self, name: &SshKeyName) -> String {
        format!("{}.pub", self.private_key_file(name))
    }

    fn configured_hosts(&self) -> Vec<SshDestination> {
        fs::read_to_string(self.ssh_folder.join("config")).map(|config| hosts_in_ssh_config(&config)).unwrap_or_default()
    }

    fn key_comment(&self) -> String {
        system::key_comment()
    }

    fn check_login_without_typing(&self, destination: &SshDestination) -> LoginCheck {
        let connection_timeout = format!("ConnectTimeout={CONNECTION_CHECK_TIMEOUT_SECONDS}");
        let arguments = [
            // Con detalle (-v), para saber si el servidor llegó a aceptar la clave.
            "-v",
            // Nunca preguntar nada: si hiciera falta contraseña o frase de paso, falla.
            "-o",
            "BatchMode=yes",
            // Un servidor nuevo se acepta la primera vez (como al decir "yes").
            "-o",
            "StrictHostKeyChecking=accept-new",
            "-o",
            &connection_timeout,
            destination.as_str(),
            "exit",
        ];
        let Some(output) = system::run_quietly("ssh", &arguments) else { return LoginCheck::DoesNotEnter };
        if output.status.success() {
            LoginCheck::EntersWithoutAsking
        } else if String::from_utf8_lossy(&output.stderr).contains("Server accepts key") {
            // El servidor la aceptaba, pero no se pudo usar sin escribir su frase de paso.
            LoginCheck::KeyAcceptedButLocked
        } else {
            LoginCheck::DoesNotEnter
        }
    }

    fn agent_status(&self) -> SshAgentStatus {
        system::agent_status()
    }

    fn enable_agent(&self) -> Result<(), String> {
        system::enable_agent()
    }
}

/// Lee un `.pub` (formato `tipo clave comentario`) si tiene al lado su clave privada.
fn key_info_from_public_file(public_file: &Path, keys_in_agent: &[String]) -> Option<SshKeyInfo> {
    if public_file.extension()? != "pub" {
        return None;
    }
    let private_file = public_file.with_extension("");
    if !private_file.exists() {
        return None;
    }
    let name = SshKeyName::parse(public_file.file_stem()?.to_str()?).ok()?;
    let public_key = fs::read_to_string(public_file).ok()?.trim().to_string();
    let mut parts = public_key.splitn(3, ' ');
    let key_type = parts.next()?.to_string();
    let key_body = parts.next()?.to_string();
    let comment = parts.next().unwrap_or_default().to_string();

    Some(SshKeyInfo {
        loaded_in_agent: keys_in_agent.iter().any(|loaded| loaded == &format!("{key_type} {key_body}")),
        has_passphrase: is_protected_with_passphrase(&private_file),
        name,
        key_type,
        comment,
        public_key,
    })
}

/// `ssh-keygen -y` solo puede sacar la clave pública con la frase de paso
/// vacía si la clave no tiene frase de paso.
fn is_protected_with_passphrase(private_file: &Path) -> bool {
    let private_file = private_file.display().to_string();
    let opens_with_empty_passphrase = system::run_quietly("ssh-keygen", &["-y", "-P", "", "-f", &private_file])
        .is_some_and(|output| output.status.success());
    !opens_with_empty_passphrase
}

/// `tipo clave` de cada clave cargada en el agente (vacío si no está en marcha).
fn public_keys_loaded_in_agent() -> Vec<String> {
    let Some(output) = system::run_quietly("ssh-add", &["-L"]) else { return Vec::new() };
    if !output.status.success() {
        return Vec::new();
    }
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| {
            let mut parts = line.split(' ');
            Some(format!("{} {}", parts.next()?, parts.next()?))
        })
        .collect()
}
