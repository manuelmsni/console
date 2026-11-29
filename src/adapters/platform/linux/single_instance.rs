//! Solo una consola abierta a la vez: la primera escucha en un socket Unix y
//! las siguientes le mandan la carpeta que se les pide (vacío: solo que se
//! muestre) y se cierran.

use std::io::{ErrorKind, Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

/// Una ruta no llega a esto; más es que algo va mal.
const LONGEST_FOLDER_MESSAGE: u64 = 64 * 1024;
/// Para que quien conecte y no cierre no deje sin atender a los demás.
const LONGEST_WAIT_FOR_MESSAGE: Duration = Duration::from_secs(3);

pub enum Startup {
    /// Somos la primera. `None` si no se pudo escuchar: la app funciona igual,
    /// solo que no se avisará de nuevos lanzamientos.
    FirstInstance(Option<LaunchRequests>),
    /// Ya había una abierta y se le ha pedido que se muestre (o que abra la carpeta).
    AlreadyRunning,
}

/// Lo que piden los lanzamientos siguientes: mostrarse o, además, abrir una
/// pestaña en una carpeta.
pub struct LaunchRequests {
    listener: UnixListener,
}

impl LaunchRequests {
    /// Llama (desde otro hilo) a `show_window` cada vez que se lance el
    /// programa otra vez sin carpeta, y a `open_folder` con la carpeta si la trae.
    pub fn answer_with(self, show_window: impl Fn() + Send + 'static, open_folder: impl Fn(String) + Send + 'static) {
        thread::spawn(move || {
            for connection in self.listener.incoming().flatten() {
                match read_message(connection) {
                    Some(folder) if folder.is_empty() => show_window(),
                    Some(folder) => open_folder(folder),
                    None => {}
                }
            }
        });
    }
}

/// `scope` separa consolas que pueden estar abiertas a la vez (ver `main.rs`).
pub fn claim_single_instance(scope: &str, folder_to_open: Option<&str>) -> Startup {
    match socket_path(scope) {
        Some(socket) => claim_socket(&socket, folder_to_open),
        None => Startup::FirstInstance(None),
    }
}

/// En `XDG_RUNTIME_DIR`, que es solo del usuario y se vacía al salir. Sin ella
/// no se usa otra carpeta compartida, donde otro usuario podría suplantarlo.
fn socket_path(scope: &str) -> Option<PathBuf> {
    let folder = PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR")?);
    let suffix = if scope.is_empty() { String::new() } else { format!("-{scope}") };
    Some(folder.join(format!("console{suffix}.sock")))
}

fn claim_socket(socket: &Path, folder_to_open: Option<&str>) -> Startup {
    if let Ok(mut running) = UnixStream::connect(socket) {
        if running.write_all(folder_to_open.unwrap_or_default().as_bytes()).is_ok() {
            return Startup::AlreadyRunning;
        }
    }
    // Nadie contesta: si está el fichero, lo dejó una que se cerró de golpe.
    match std::fs::remove_file(socket) {
        Err(error) if error.kind() != ErrorKind::NotFound => Startup::FirstInstance(None),
        _ => Startup::FirstInstance(UnixListener::bind(socket).ok().map(|listener| LaunchRequests { listener })),
    }
}

fn read_message(connection: UnixStream) -> Option<String> {
    connection.set_read_timeout(Some(LONGEST_WAIT_FOR_MESSAGE)).ok()?;
    let mut message = String::new();
    connection.take(LONGEST_FOLDER_MESSAGE).read_to_string(&mut message).ok()?;
    Some(message)
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use super::*;

    #[test]
    fn a_second_launch_hands_its_folder_to_the_first_one() {
        let socket = std::env::temp_dir().join(format!("console-test-{}.sock", std::process::id()));
        // Un fichero abandonado no impide ser la primera.
        std::fs::write(&socket, "").unwrap();
        let Startup::FirstInstance(Some(requests)) = claim_socket(&socket, None) else { panic!("debería ser la primera") };
        let (sender, receiver) = mpsc::channel();
        let shown = sender.clone();
        requests.answer_with(move || shown.send(String::new()).unwrap(), move |folder| sender.send(folder).unwrap());

        assert!(matches!(claim_socket(&socket, Some("/tmp/a b")), Startup::AlreadyRunning));
        assert_eq!(receiver.recv_timeout(Duration::from_secs(5)).unwrap(), "/tmp/a b");
        assert!(matches!(claim_socket(&socket, None), Startup::AlreadyRunning));
        assert_eq!(receiver.recv_timeout(Duration::from_secs(5)).unwrap(), "");
        let _ = std::fs::remove_file(&socket);
    }
}
