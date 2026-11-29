//! Dominio: las reglas de la aplicación, sin saber nada de ventanas,
//! ficheros ni procesos. Todo lo de aquí se puede probar con tests simples.

pub mod app_settings;
pub mod command_history;
pub mod command_library;
pub mod google_oauth;
// En Windows la clave la da el sistema (DPAPI): solo se usa en los tests.
#[cfg(any(test, all(not(windows), not(feature = "portable"))))]
#[cfg_attr(windows, allow(dead_code))]
pub mod data_key;
pub mod history_scrollbar;
pub mod hover_feedback;
pub mod local_time;
pub mod macro_bar;
#[cfg_attr(all(windows, not(feature = "portable")), allow(dead_code))]
pub mod master_password;
pub mod program_shortcut;
pub mod saved_places;
pub mod screen_snapshot;
pub mod settings_backup;
pub mod shell_profile;
pub mod shell_prompt;
pub mod ssh;
pub mod startup;
pub mod tab_journal;
pub mod terminal_grid;
pub mod terminal_keys;
pub mod terminal_mouse;
pub mod updates;
pub mod web_links;
