//! Pestaña "Copia de seguridad" de los ajustes: conectar Google Drive, guardar
//! en él la configuración y restaurarla.
//!
//! Lo que va por internet se hace en otro hilo; cada fotograma se recoge lo que haya terminado (`keep_cloud_backup_going`).
//! Restaurar escribe en disco y recarga lo que se ve en el hilo de la ventana;
//! si algo de la copia no se puede leer, se vuelve a dejar todo como estaba.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;
use std::thread;

use eframe::egui::{self, Align, Layout, RichText, Ui};

use super::material_widgets::{filled_button, text_button};
use super::places_tab::PlacesTabState;
use super::settings_window::{card, section_header};
use super::theme::palette;
use super::ConsoleApp;
use crate::application::ports::{CloudAccount, CloudBackupInfo};
use crate::application::settings_backup_service::SettingsBackupService;
use crate::application::terminal_tabs::AutosavePolicy;
use crate::domain::settings_backup::SettingsSnapshot;
use crate::i18n::{self, tr, tr_args};

pub(super) struct CloudBackup {
    service: SettingsBackupService,
    account: Option<CloudAccount>,
    latest: LatestBackup,
    task: Option<Task>,
    /// Pulsado "Guardar" o "Restaurar": falta confirmarlo.
    confirming: Option<Confirm>,
    /// Lo último que ha pasado, para decirlo en la pestaña.
    message: Option<Message>,
}

enum LatestBackup {
    /// Aún no se ha mirado (o hay que volver a mirar).
    Unknown,
    Loading(Receiver<Result<Option<CloudBackupInfo>, String>>),
    Known(Option<CloudBackupInfo>),
    Failed,
}

enum Task {
    Connecting { cancelled: Arc<AtomicBool>, result: Receiver<Result<CloudAccount, String>> },
    Disconnecting(Receiver<Result<(), String>>),
    BackingUp(Receiver<Result<CloudBackupInfo, String>>),
    Restoring(Receiver<Result<SettingsSnapshot, String>>),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Confirm {
    BackUp,
    Restore,
}

struct Message {
    text: String,
    is_error: bool,
}

impl Message {
    fn done(text: String) -> Option<Self> {
        Some(Self { text, is_error: false })
    }

    fn problem(text: String) -> Option<Self> {
        Some(Self { text, is_error: true })
    }
}

/// Lo pulsado en la pestaña; se aplica después de dibujarla.
pub(super) enum BackupAction {
    Connect,
    CancelConnecting,
    Disconnect,
    CheckLatest,
    BackUp,
    Restore,
}

impl CloudBackup {
    pub(super) fn new(service: SettingsBackupService) -> Self {
        Self {
            account: service.account(),
            service,
            latest: LatestBackup::Unknown,
            task: None,
            confirming: None,
            message: None,
        }
    }
}

/// Hace `job` en otro hilo y despierta la ventana al terminar.
fn in_background<T: Send + 'static>(egui_context: &egui::Context, job: impl FnOnce() -> T + Send + 'static) -> Receiver<T> {
    let (send_result, result) = mpsc::channel();
    let context_to_wake_up = egui_context.clone();
    thread::spawn(move || {
        let _ = send_result.send(job());
        context_to_wake_up.request_repaint();
    });
    result
}

pub(super) fn show_backup_tab(ui: &mut Ui, backup: &mut CloudBackup) -> Vec<BackupAction> {
    let mut actions = Vec::new();
    if backup.account.is_some() && matches!(backup.latest, LatestBackup::Unknown) && backup.task.is_none() {
        actions.push(BackupAction::CheckLatest);
    }
    show_account_section(ui, backup, &mut actions);
    if backup.account.is_some() {
        ui.add_space(20.0);
        show_copy_section(ui, backup, &mut actions);
    }
    actions
}

fn explanation(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).small().color(palette::ON_SURFACE_VARIANT));
}

fn show_account_section(ui: &mut Ui, backup: &mut CloudBackup, actions: &mut Vec<BackupAction>) {
    section_header(ui, &tr("backup.drive.title"), |_| {});
    card(ui, |ui| {
        explanation(ui, &tr("backup.drive.explanation"));
        ui.add_space(10.0);
        match (&backup.account, &backup.task) {
            (_, Some(Task::Connecting { .. })) => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(tr("backup.drive.waiting_for_browser"));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if text_button(ui, &tr("common.cancel")).clicked() {
                            actions.push(BackupAction::CancelConnecting);
                        }
                    });
                });
            }
            (None, task) => {
                ui.add_enabled_ui(task.is_none(), |ui| {
                    if filled_button(ui, &tr("backup.drive.connect")).clicked() {
                        actions.push(BackupAction::Connect);
                    }
                });
            }
            (Some(account), task) => {
                ui.horizontal(|ui| {
                    let who = account.email.clone().unwrap_or_else(|| tr("backup.drive.unknown_account"));
                    ui.label(tr_args("backup.drive.connected_as", &[("account", &who)]));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if matches!(task, Some(Task::Disconnecting(_))) {
                            ui.spinner();
                        } else if ui.add_enabled(task.is_none(), egui::Button::new(tr("backup.drive.disconnect")).frame(false)).clicked() {
                            actions.push(BackupAction::Disconnect);
                        }
                    });
                });
            }
        }
        if backup.account.is_none() {
            show_message(ui, backup);
        }
    });
}

fn show_copy_section(ui: &mut Ui, backup: &mut CloudBackup, actions: &mut Vec<BackupAction>) {
    section_header(ui, &tr("backup.copy.title"), |_| {});
    card(ui, |ui| {
        let latest = match &backup.latest {
            LatestBackup::Known(latest) => latest.clone(),
            _ => None,
        };
        ui.horizontal(|ui| match &backup.latest {
            LatestBackup::Unknown | LatestBackup::Loading(_) => {
                ui.spinner();
                ui.label(tr("backup.copy.checking"));
            }
            LatestBackup::Known(Some(info)) => {
                ui.label(tr_args("backup.copy.latest", &[("date", &info.created), ("version", &info.app_version)]));
            }
            LatestBackup::Known(None) => {
                ui.label(tr("backup.copy.none_yet"));
            }
            LatestBackup::Failed => {
                ui.label(RichText::new(tr("backup.copy.check_failed")).color(palette::ERROR));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if text_button(ui, &tr("backup.copy.retry")).clicked() {
                        actions.push(BackupAction::CheckLatest);
                    }
                });
            }
        });
        ui.add_space(12.0);

        match backup.confirming {
            Some(confirm) => show_confirmation(ui, backup, confirm, latest.as_ref(), actions),
            None => show_buttons(ui, backup, latest.as_ref()),
        }
        show_message(ui, backup);
    });
}

fn show_buttons(ui: &mut Ui, backup: &mut CloudBackup, latest: Option<&CloudBackupInfo>) {
    ui.horizontal(|ui| match &backup.task {
        Some(Task::BackingUp(_)) => {
            ui.spinner();
            ui.label(tr("backup.copy.saving"));
        }
        Some(Task::Restoring(_)) => {
            ui.spinner();
            ui.label(tr("backup.copy.restoring"));
        }
        task => {
            let is_idle = task.is_none() && matches!(backup.latest, LatestBackup::Known(_));
            ui.add_enabled_ui(is_idle, |ui| {
                if filled_button(ui, &tr("backup.copy.save")).clicked() {
                    backup.message = None;
                    backup.confirming = Some(Confirm::BackUp);
                }
                ui.add_enabled_ui(latest.is_some(), |ui| {
                    if text_button(ui, &tr("backup.copy.restore")).clicked() {
                        backup.message = None;
                        backup.confirming = Some(Confirm::Restore);
                    }
                });
            });
        }
    });
}

fn show_confirmation(ui: &mut Ui, backup: &mut CloudBackup, confirm: Confirm, latest: Option<&CloudBackupInfo>, actions: &mut Vec<BackupAction>) {
    let (question, yes) = match (confirm, latest) {
        (Confirm::BackUp, Some(info)) => (tr_args("backup.confirm.replace", &[("date", &info.created)]), tr("backup.confirm.replace_yes")),
        (Confirm::BackUp, None) => (tr("backup.confirm.first"), tr("backup.copy.save")),
        (Confirm::Restore, info) => (
            tr_args("backup.confirm.restore", &[("date", &info.map(|info| info.created.clone()).unwrap_or_default())]),
            tr("backup.confirm.restore_yes"),
        ),
    };
    ui.label(RichText::new(question).color(palette::ON_SURFACE));
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        if filled_button(ui, &yes).clicked() {
            backup.confirming = None;
            actions.push(match confirm {
                Confirm::BackUp => BackupAction::BackUp,
                Confirm::Restore => BackupAction::Restore,
            });
        }
        if text_button(ui, &tr("common.cancel")).clicked() {
            backup.confirming = None;
        }
    });
}

fn show_message(ui: &mut Ui, backup: &CloudBackup) {
    if let Some(message) = &backup.message {
        ui.add_space(10.0);
        let color = if message.is_error { palette::ERROR } else { palette::PRIMARY };
        ui.label(RichText::new(&message.text).color(color));
    }
}

impl ConsoleApp {
    pub(super) fn apply_backup_actions(&mut self, actions: Vec<BackupAction>) {
        let egui_context = self.egui_context.clone();
        let Some(backup) = &mut self.cloud_backup else { return };
        for action in actions {
            let service = backup.service.clone();
            match action {
                BackupAction::Connect => {
                    backup.message = None;
                    let cancelled = Arc::new(AtomicBool::new(false));
                    let cancelled_in_thread = cancelled.clone();
                    let result = in_background(&egui_context, move || service.connect(&cancelled_in_thread));
                    backup.task = Some(Task::Connecting { cancelled, result });
                }
                BackupAction::CancelConnecting => {
                    if let Some(Task::Connecting { cancelled, .. }) = &backup.task {
                        cancelled.store(true, Ordering::Relaxed);
                    }
                }
                BackupAction::Disconnect => {
                    backup.message = None;
                    backup.task = Some(Task::Disconnecting(in_background(&egui_context, move || service.disconnect())));
                }
                BackupAction::CheckLatest => {
                    backup.latest = LatestBackup::Loading(in_background(&egui_context, move || service.latest_backup()));
                }
                BackupAction::BackUp => {
                    backup.task = Some(Task::BackingUp(in_background(&egui_context, move || service.back_up())));
                }
                BackupAction::Restore => {
                    backup.task = Some(Task::Restoring(in_background(&egui_context, move || service.fetch_backup())));
                }
            }
        }
    }

    /// En cada fotograma: recoge lo que hayan terminado los hilos.
    pub(super) fn keep_cloud_backup_going(&mut self) {
        let Some(backup) = &mut self.cloud_backup else { return };
        if let LatestBackup::Loading(result) = &backup.latest {
            match result.try_recv() {
                Ok(Ok(latest)) => backup.latest = LatestBackup::Known(latest),
                Ok(Err(error)) => {
                    backup.latest = LatestBackup::Failed;
                    backup.message = Message::problem(error);
                }
                Err(mpsc::TryRecvError::Empty) => {}
                Err(mpsc::TryRecvError::Disconnected) => backup.latest = LatestBackup::Failed,
            }
        }

        let finished = match &backup.task {
            None => return,
            Some(Task::Connecting { result, .. }) => result.try_recv().map(Finished::Connected),
            Some(Task::Disconnecting(result)) => result.try_recv().map(Finished::Disconnected),
            Some(Task::BackingUp(result)) => result.try_recv().map(Finished::BackedUp),
            Some(Task::Restoring(result)) => result.try_recv().map(Finished::Fetched),
        };
        let finished = match finished {
            Ok(finished) => finished,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => Finished::Lost,
        };
        backup.task = None;
        match finished {
            Finished::Connected(Ok(account)) => {
                backup.account = Some(account);
                backup.latest = LatestBackup::Unknown;
            }
            Finished::Disconnected(Ok(())) => {
                backup.latest = LatestBackup::Unknown;
                backup.message = Message::done(tr("backup.drive.disconnected"));
            }
            Finished::BackedUp(Ok(info)) => {
                backup.latest = LatestBackup::Known(Some(info));
                backup.message = Message::done(tr("backup.copy.saved"));
            }
            Finished::Fetched(Ok(snapshot)) => {
                let message = match self.apply_restored_settings(&snapshot) {
                    Ok(()) => Message::done(tr("backup.copy.restored")),
                    Err(error) => Message::problem(error),
                };
                if let Some(backup) = &mut self.cloud_backup {
                    backup.message = message;
                }
            }
            Finished::Connected(Err(error))
            | Finished::Disconnected(Err(error))
            | Finished::BackedUp(Err(error))
            | Finished::Fetched(Err(error)) => backup.message = Message::problem(error),
            Finished::Lost => {}
        }
        // Un error puede ser que la conexión ya no vale: se mira si sigue.
        if let Some(backup) = &mut self.cloud_backup {
            backup.account = backup.service.account();
        }
    }

    /// Pone en disco lo de la copia y lo recarga todo. Si algo de la copia no
    /// se puede usar, vuelve a dejar lo que había.
    fn apply_restored_settings(&mut self, snapshot: &SettingsSnapshot) -> Result<(), String> {
        let Some(service) = self.cloud_backup.as_ref().map(|backup| backup.service.clone()) else { return Ok(()) };
        let previous = service.current_snapshot()?;
        let outcome = service.write_snapshot(snapshot).and_then(|()| self.reload_saved_configuration());
        if let Err(error) = outcome {
            let _ = service.write_snapshot(&previous);
            let _ = self.reload_saved_configuration();
            return Err(tr_args("backup.error.restore_failed", &[("error", &error)]));
        }
        Ok(())
    }

    /// Vuelve a leer de disco comandos, macros, rutas, servidores y ajustes, y
    /// aplica lo que cambia en la ventana (idioma, autoguardado...).
    fn reload_saved_configuration(&mut self) -> Result<(), String> {
        self.command_library.reload()?;
        self.macro_bar.reload()?;
        self.saved_places.reload()?;
        self.ssh_settings.reload_servers()?;
        self.app_settings.reload()?;

        i18n::set_language(self.app_settings.settings().language.as_deref(), &self.system_language);
        self.terminal_tabs.set_autosave_policy(AutosavePolicy::from_settings(&self.app_settings.settings().autosave));
        if self.folder_context_menu_is_enabled {
            self.set_folder_context_menu(true);
        }
        // Lo que estuviera abierto apunta a comandos o macros que quizá ya no existen.
        self.library_dialog = None;
        self.macro_dialog = None;
        self.renaming = None;
        self.pending_command_click = None;
        self.macro_menus = Default::default();
        if let Some(settings) = &mut self.settings_window {
            *settings.places_mut() = PlacesTabState::default();
        }
        Ok(())
    }
}

enum Finished {
    Connected(Result<CloudAccount, String>),
    Disconnected(Result<(), String>),
    BackedUp(Result<CloudBackupInfo, String>),
    Fetched(Result<SettingsSnapshot, String>),
    /// El hilo terminó sin contestar (no debería pasar).
    Lost,
}
