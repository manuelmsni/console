//! Lo que depende del sistema operativo, en un solo sitio. Cada sistema tiene
//! su carpeta (`windows/` y `linux/`) y todas ofrecen lo mismo, con los
//! mismos nombres, para que el resto del programa no sepa en cuál está:
//!
//! | Nombre                                      | Para qué                                                    |
//! |---------------------------------------------|-------------------------------------------------------------|
//! | `SystemClock`                               | La hora local (puerto `Clock`).                              |
//! | `system_display_language()`                 | Código del idioma del sistema, p. ej. `"es-ES"`.             |
//! | `SystemWebBrowser`                          | Abrir enlaces en el navegador (puerto `WebBrowser`).         |
//! | `SystemCommandRunner`                       | Ejecutar las macros en el equipo, sin ventana (puerto `SystemCommandRunner`). |
//! | `SystemUserCipher`                          | Cifrar los ficheros con la cuenta del usuario (sin contraseña). |
//! | `claim_single_instance(scope, folder)`, `InstanceStartup`, `LaunchRequests` | Una sola consola abierta a la vez (por `scope`); lanzarla otra vez la muestra o le hace abrir una pestaña en `folder`. |
//! | `SystemFolderContextMenu`                   | "Abrir Console aquí" en el menú de las carpetas (puerto `FolderContextMenu`). |
//! | `SystemProgramShortcuts`                    | Accesos directos en el menú de aplicaciones y el escritorio (puerto `ProgramShortcuts`). |
//! | `SystemSshTools`                            | Claves, agente y conexiones SSH (puerto `SshTools`).         |
//! | `MainWindow`                                | Esconder y volver a mostrar la ventana (bandeja del sistema). |
//! | `available_shell_profiles()`                | Terminales que se pueden abrir; la primera es la principal.  |
//! | `OPERATING_SYSTEM`                          | Qué sistema es, para elegir su ejecutable al actualizar.     |
//! | `wait_for_process_to_exit(pid)`             | Esperar a que se cierre la versión anterior tras actualizar. |
//! | `prepare_terminal_host(folder)`             | Antes de la primera pestaña: dejar lista la pseudoterminal (en Windows, la ConPTY moderna; en otros, nada). |
//!
//! Para llevar la aplicación a otro sistema basta con añadir su carpeta con
//! todo lo de la tabla y elegirla abajo con `#[cfg(...)]`.

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use self::windows::*;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use self::linux::*;

// Los accesos directos de Linux son solo ficheros: se prueban también en Windows.
#[cfg(all(test, windows))]
#[path = "linux/program_shortcuts.rs"]
mod linux_program_shortcuts;

#[cfg(not(any(windows, target_os = "linux")))]
compile_error!(
    "La consola solo funciona en Windows y Linux. Para otro sistema, añade su carpeta en \
     src/adapters/platform/ con lo que lista la tabla de src/adapters/platform/mod.rs."
);
