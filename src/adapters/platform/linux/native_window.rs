use std::sync::OnceLock;

use eframe::egui;

static EGUI_CONTEXT: OnceLock<egui::Context> = OnceLock::new();

/// La ventana principal, manejada a través de egui. Sin bandeja del sistema
/// todavía, así que nunca se esconde: cerrarla sale del programa.
#[derive(Clone, Copy)]
pub struct MainWindow;

impl MainWindow {
    /// La bandeja necesita GTK y su propio bucle de eventos: pendiente.
    pub const SUPPORTS_SYSTEM_TRAY: bool = false;

    pub fn of(creation_context: &eframe::CreationContext) -> Option<Self> {
        let _ = EGUI_CONTEXT.set(creation_context.egui_ctx.clone());
        Some(Self)
    }

    pub fn hide(self) {
        self.send(egui::ViewportCommand::Minimized(true));
    }

    pub fn show(self) {
        self.send(egui::ViewportCommand::Minimized(false));
        self.send(egui::ViewportCommand::Focus);
    }

    fn send(self, command: egui::ViewportCommand) {
        if let Some(context) = EGUI_CONTEXT.get() {
            context.send_viewport_cmd(command);
        }
    }
}
