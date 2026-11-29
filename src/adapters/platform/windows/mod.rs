//! Windows: ConPTY la pone `portable-pty` (con la versión moderna incluida en
//! `bundled_conpty`); aquí va lo demás que solo existe en
//! Windows (DPAPI, eventos con nombre, servicio ssh-agent, API Win32...).

mod bundled_conpty;
mod clock;
mod explorer_menu;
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
// La portable cifra con contraseña, no con la cuenta de Windows.
#[cfg(not(feature = "portable"))]
mod user_encryption;
mod web_browser;

pub use bundled_conpty::use_bundled_conpty as prepare_terminal_host;
pub use clock::WindowsClock as SystemClock;
pub use explorer_menu::ExplorerFolderMenu as SystemFolderContextMenu;
pub use language::windows_display_language as system_display_language;
pub use native_window::MainWindow;
pub use openssh::OpenSshTools as SystemSshTools;
pub use process::{wait_for_process_to_exit, OPERATING_SYSTEM};
pub use program_shortcuts::WindowsShortcuts as SystemProgramShortcuts;
pub use shell_profiles::available_shell_profiles;
pub use system_commands::WindowsCommandRunner as SystemCommandRunner;
pub use single_instance::{claim_single_instance, LaunchRequests, Startup as InstanceStartup};
#[cfg(not(feature = "portable"))]
pub use user_encryption::WindowsUserCipher as SystemUserCipher;
pub use web_browser::WindowsWebBrowser as SystemWebBrowser;