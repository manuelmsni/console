//! Linux: el PTY lo pone `portable-pty`; aquí va lo demás que depende del
//! sistema. Pendiente: bandeja del sistema y "Abrir Console aquí".

mod clock;
mod folder_menu;
mod language;
mod native_window;
#[path = "../openssh.rs"]
mod openssh;
mod openssh_system;
mod process;
mod program_shortcuts;
mod shell_profiles;
mod single_instance;
mod system_commands;
// La portable cifra siempre con contraseña.
#[cfg(not(feature = "portable"))]
mod user_encryption;
mod web_browser;

// La portable no usa el llavero, pero Cargo no quita una dependencia según la variante.
#[cfg(feature = "portable")]
use keyring as _;

pub use clock::LinuxClock as SystemClock;
pub use folder_menu::NoFolderMenu as SystemFolderContextMenu;
pub use language::linux_display_language as system_display_language;
pub use native_window::MainWindow;
pub use openssh::OpenSshTools as SystemSshTools;
pub use process::{wait_for_process_to_exit, OPERATING_SYSTEM};
pub use program_shortcuts::DesktopEntryShortcuts as SystemProgramShortcuts;
pub use shell_profiles::available_shell_profiles;
pub use single_instance::{claim_single_instance, LaunchRequests, Startup as InstanceStartup};
pub use system_commands::LinuxCommandRunner as SystemCommandRunner;
#[cfg(not(feature = "portable"))]
pub use user_encryption::user_encryption;
pub use web_browser::LinuxWebBrowser as SystemWebBrowser;

/// En Linux no hay que preparar nada antes de la primera pestaña.
pub fn prepare_terminal_host(_folder: &std::path::Path) -> Result<(), String> {
    Ok(())
}
