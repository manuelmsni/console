//! Lo propio de Windows para OpenSSH (`C:\Windows\System32\OpenSSH`): el
//! servicio ssh-agent y lanzar los programas sin ventana.

use std::os::windows::process::CommandExt;
use std::process::{Command, Stdio};

use windows_sys::Win32::Foundation::{GetLastError, ERROR_SERVICE_DOES_NOT_EXIST};
use windows_sys::Win32::System::Services::{
    CloseServiceHandle, OpenSCManagerW, OpenServiceW, QueryServiceStatus, SC_MANAGER_CONNECT, SERVICE_QUERY_STATUS,
    SERVICE_RUNNING, SERVICE_STATUS,
};

use crate::domain::ssh::SshAgentStatus;
use crate::i18n::tr;

/// Que `ssh`, `ssh-keygen` y `ssh-add` no abran una ventana negra un instante.
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const AGENT_SERVICE_NAME: &str = "ssh-agent";

pub fn key_comment() -> String {
    let user = std::env::var("USERNAME").unwrap_or_else(|_| "usuario".into());
    let computer = std::env::var("COMPUTERNAME").unwrap_or_else(|_| "windows".into());
    format!("{user}@{computer}")
}

pub fn enable_agent() -> Result<(), String> {
    // Se abre un PowerShell como administrador (Windows muestra su aviso de
    // permiso) que deja el servicio en inicio automático y lo arranca.
    let as_administrator = "Set-Service ssh-agent -StartupType Automatic; Start-Service ssh-agent";
    let launcher = format!(
        "Start-Process powershell -Verb RunAs -Wait -WindowStyle Hidden -ArgumentList '-NoProfile -Command {as_administrator}'"
    );
    run_quietly("powershell", &["-NoProfile", "-Command", &launcher]);

    match agent_status() {
        SshAgentStatus::Running => Ok(()),
        SshAgentStatus::NotInstalled => Err(tr("ssh.error.agent_not_installed")),
        SshAgentStatus::Stopped => Err(tr("ssh.error.agent_not_enabled")),
    }
}

/// Se pregunta a Windows por el servicio con su API: devuelve números, no
/// texto, así que funciona igual con Windows en cualquier idioma.
pub fn agent_status() -> SshAgentStatus {
    let service_name: Vec<u16> = AGENT_SERVICE_NAME.encode_utf16().chain(Some(0)).collect();
    // Seguro: se abren y cierran los handles en este mismo bloque; el nombre termina en 0.
    unsafe {
        let service_manager = OpenSCManagerW(std::ptr::null(), std::ptr::null(), SC_MANAGER_CONNECT);
        if service_manager.is_null() {
            return SshAgentStatus::Stopped;
        }
        let service = OpenServiceW(service_manager, service_name.as_ptr(), SERVICE_QUERY_STATUS);
        let status = if service.is_null() {
            if GetLastError() == ERROR_SERVICE_DOES_NOT_EXIST {
                SshAgentStatus::NotInstalled
            } else {
                SshAgentStatus::Stopped
            }
        } else {
            let mut service_status: SERVICE_STATUS = std::mem::zeroed();
            let is_running =
                QueryServiceStatus(service, &mut service_status) != 0 && service_status.dwCurrentState == SERVICE_RUNNING;
            CloseServiceHandle(service);
            if is_running {
                SshAgentStatus::Running
            } else {
                SshAgentStatus::Stopped
            }
        };
        CloseServiceHandle(service_manager);
        status
    }
}

/// Ejecuta un programa sin ventana ni entrada; `None` si no se pudo lanzar.
pub fn run_quietly(program: &str, arguments: &[&str]) -> Option<std::process::Output> {
    Command::new(program)
        .args(arguments)
        .stdin(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()
}
