use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};
use std::thread;

use crate::application::ports::SystemCommandRunner;
use crate::i18n::tr_args;

/// Ejecuta las macros con `sh -c`, en la carpeta del usuario.
pub struct LinuxCommandRunner;

impl SystemCommandRunner for LinuxCommandRunner {
    fn start(&self, command_line: &str) -> Result<(), String> {
        let mut command = Command::new("sh");
        command
            .args(["-c", command_line])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            // En su propio grupo: no le llega el Ctrl+C de quien lanzó la consola.
            .process_group(0);
        if let Some(home) = dirs::home_dir() {
            command.current_dir(home);
        }
        let mut child = command
            .spawn()
            .map_err(|error| tr_args("macros.error.start", &[("command", &command_line), ("error", &error)]))?;
        // No se espera aquí; un hilo lo recoge al terminar.
        thread::spawn(move || child.wait());
        Ok(())
    }
}
