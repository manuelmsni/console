//! Ventana de ajustes, organizada en pestañas. Para añadir una sección nueva:
//! un valor más en `SettingsTab` y su módulo con lo que se dibuja dentro.

use eframe::egui::{self, Align, Align2, Frame, Key, Layout, Margin, RichText, Rounding, ScrollArea, Ui};
use egui_material_icons::icons::{ICON_BOOKMARKS, ICON_CLOSE, ICON_CLOUD_UPLOAD, ICON_KEYBOARD, ICON_SETTINGS, ICON_VPN_KEY};

use super::backup_tab::{show_backup_tab, BackupAction};
use super::dialog_backdrop::{backdrop_was_clicked, keep_dialog_on_top};
use super::general_tab::{show_general_tab, GeneralAction, NewTabsOverview, UpdatesOverview};
use super::material_widgets::{icon_button, section_tab};
use super::places_tab::{PlacesAction, PlacesOverview, PlacesTabState};
use super::shortcuts_tab::{ShortcutsAction, ShortcutsTabState};
use super::ssh_keys_tab::{SshKeysAction, SshKeysTabState};
use super::theme::palette;
use super::ConsoleApp;
use crate::i18n::tr;

const WINDOW_WIDTH: f32 = 640.0;
const CONTENT_HEIGHT: f32 = 460.0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum SettingsTab {
    General,
    Places,
    Shortcuts,
    SshKeys,
    /// Solo si este programa trae la copia en Google Drive.
    Backup,
}

impl SettingsTab {
    const ALL: [SettingsTab; 5] =
        [SettingsTab::General, SettingsTab::Places, SettingsTab::Shortcuts, SettingsTab::SshKeys, SettingsTab::Backup];

    fn icon(self) -> &'static str {
        match self {
            SettingsTab::General => ICON_SETTINGS,
            SettingsTab::Places => ICON_BOOKMARKS,
            SettingsTab::Shortcuts => ICON_KEYBOARD,
            SettingsTab::SshKeys => ICON_VPN_KEY,
            SettingsTab::Backup => ICON_CLOUD_UPLOAD,
        }
    }

    fn title(self) -> String {
        match self {
            SettingsTab::General => tr("settings.tab.general"),
            SettingsTab::Places => tr("settings.tab.places"),
            SettingsTab::Shortcuts => tr("settings.tab.shortcuts"),
            SettingsTab::SshKeys => tr("settings.tab.ssh_keys"),
            SettingsTab::Backup => tr("settings.tab.backup"),
        }
    }
}

/// Lo que se ha pedido en la pestaña visible; se aplica después de dibujarla.
enum TabActions {
    General(Vec<GeneralAction>),
    Places(Vec<PlacesAction>),
    Shortcuts(Vec<ShortcutsAction>),
    SshKeys(Vec<SshKeysAction>),
    Backup(Vec<BackupAction>),
}

pub(super) struct SettingsWindow {
    active_tab: SettingsTab,
    places: PlacesTabState,
    shortcuts: ShortcutsTabState,
    ssh_keys: SshKeysTabState,
}

impl SettingsWindow {
    pub fn ssh_keys_mut(&mut self) -> &mut SshKeysTabState {
        &mut self.ssh_keys
    }

    pub fn shortcuts_mut(&mut self) -> &mut ShortcutsTabState {
        &mut self.shortcuts
    }

    pub fn places_mut(&mut self) -> &mut PlacesTabState {
        &mut self.places
    }
}

impl ConsoleApp {
    pub(super) fn open_settings(&mut self) {
        self.refresh_program_shortcuts();
        // Por si se han creado claves por fuera desde la última vez.
        if let Err(error) = self.ssh_settings.reload_keys() {
            self.show_status(error);
        }
        self.settings_window = Some(SettingsWindow {
            active_tab: SettingsTab::General,
            places: PlacesTabState::default(),
            shortcuts: ShortcutsTabState::default(),
            ssh_keys: SshKeysTabState::new(self.ssh_settings.keys()),
        });
    }

    pub(super) fn close_settings(&mut self) {
        self.settings_window = None;
    }

    pub(super) fn show_settings_window(&mut self, egui_context: &egui::Context) {
        let Some(settings) = &mut self.settings_window else { return };
        // Mientras se graba un atajo, Esc es para cancelar la grabación.
        let mut close_requested = !settings.shortcuts.is_recording()
            && egui_context.input_mut(|input| input.consume_key(egui::Modifiers::NONE, Key::Escape));
        let mut active_tab = settings.active_tab;

        let mut tab_actions = None;
        let clicked_outside = backdrop_was_clicked(egui_context);
        let window = egui::Window::new("Ajustes")
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .show(egui_context, |ui| {
                ui.set_width(WINDOW_WIDTH);
                ui.horizontal(|ui| {
                    ui.label(RichText::new(tr("settings.title")).size(22.0));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if icon_button(ui, ICON_CLOSE, &tr("settings.close")).clicked() {
                            close_requested = true;
                        }
                    });
                });
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let has_backup = self.cloud_backup.is_some();
                    for tab in SettingsTab::ALL.into_iter().filter(|&tab| tab != SettingsTab::Backup || has_backup) {
                        if section_tab(ui, tab.icon(), &tab.title(), tab == active_tab).clicked() {
                            active_tab = tab;
                        }
                    }
                });
                ui.add_space(12.0);
                ScrollArea::vertical().max_height(CONTENT_HEIGHT).auto_shrink([false, true]).show(ui, |ui| {
                    tab_actions = Some(match active_tab {
                        SettingsTab::General => {
                            let updates = UpdatesOverview {
                                current_version: self.updates.current_version(),
                                is_checking: self.updates.is_checking(),
                            };
                            let new_tabs = NewTabsOverview {
                                shell_profiles: &self.shell_profiles,
                                folder_context_menu_is_enabled: self
                                    .folder_context_menu
                                    .as_ref()
                                    .map(|_| self.folder_context_menu_is_enabled),
                            };
                            TabActions::General(show_general_tab(
                                ui,
                                self.app_settings.settings(),
                                &new_tabs,
                                &self.enabled_program_shortcuts,
                                &updates,
                            ))
                        }
                        SettingsTab::Places => {
                            let known_servers = self.ssh_settings.known_destinations();
                            let overview = PlacesOverview {
                                shell_profiles: &self.shell_profiles,
                                places: self.saved_places.places(),
                                ssh_servers: &known_servers,
                            };
                            TabActions::Places(settings.places.show(ui, &overview))
                        }
                        SettingsTab::Shortcuts => TabActions::Shortcuts(settings.shortcuts.show(ui, self.app_settings.settings())),
                        SettingsTab::SshKeys => TabActions::SshKeys(settings.ssh_keys.show(ui, &self.ssh_settings)),
                        SettingsTab::Backup => match &mut self.cloud_backup {
                            Some(backup) => TabActions::Backup(show_backup_tab(ui, backup)),
                            None => TabActions::Backup(Vec::new()),
                        },
                    });
                });
            });

        keep_dialog_on_top(egui_context, &window);
        if clicked_outside {
            close_requested = true;
        }
        settings.active_tab = active_tab;
        match tab_actions {
            Some(TabActions::General(actions)) => self.apply_general_actions(actions),
            Some(TabActions::Places(actions)) => self.apply_places_actions(actions),
            Some(TabActions::Shortcuts(actions)) => self.apply_shortcuts_actions(actions),
            Some(TabActions::SshKeys(actions)) => self.apply_ssh_keys_actions(actions, egui_context),
            Some(TabActions::Backup(actions)) => self.apply_backup_actions(actions),
            None => {}
        }
        if close_requested {
            self.close_settings();
        }
    }
}

/// Título de una sección, con sitio a la derecha para algún botón.
pub(super) fn section_header(ui: &mut Ui, title: &str, trailing: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(title).size(16.0).strong());
        ui.with_layout(Layout::right_to_left(Align::Center), trailing);
    });
}

/// Recuadro con fondo para agrupar una lista o unas opciones.
pub(super) fn card(ui: &mut Ui, contents: impl FnOnce(&mut Ui)) {
    Frame::none()
        .fill(palette::SURFACE_CONTAINER_LOW)
        .rounding(Rounding::same(12.0))
        .inner_margin(Margin::same(12.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            contents(ui);
        });
}
