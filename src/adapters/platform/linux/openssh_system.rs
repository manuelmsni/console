//! Lo propio de Linux para OpenSSH: el agente es el de la sesión
//! (`SSH_AUTH_SOCK`), que arranca el escritorio.

use std::process::{Command, Stdio};

use crate::domain::ssh::SshAgentStatus;
use crate::i18n::tr;

pub fn key_comment() -> String {
    let user = std::env::var("USER").unwrap_or_else(|_| "usuario".into());
    let computer = std::fs::read_to_string("/etc/hostname").unwrap_or_default();
    let computer = computer.trim();
    format!("{user}@{}", if computer.is_empty() { "linux" } else { computer })
}

/// `ssh-add -l` sale con 2 si no puede hablar con ningún agente.
pub fn agent_status() -> SshAgentStatus {
    match run_quietly("ssh-add", &["-l"]) {
        None => SshAgentStatus::NotInstalled,
        Some(output) if output.status.code() == Some(2) => SshAgentStatus::Stopped,
        Some(_) => SshAgentStatus::Running,
    }
}

/// Un agente arrancado desde aquí no lo verían las terminales ya abiertas.
pub fn enable_agent() -> Result<(), String> {
    Err(tr("ssh.error.agent_not_enabled"))
}

pub fn run_quietly(program: &str, arguments: &[&str]) -> Option<std::process::Output> {
    Command::new(program).args(arguments).stdin(Stdio::null()).output().ok()
}
