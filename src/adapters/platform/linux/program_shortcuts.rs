//! Linux: los accesos directos son ficheros `.desktop`, en el menú de
//! aplicaciones (`~/.local/share/applications`) y en el escritorio. Un programa
//! de Linux no lleva el icono dentro, así que se guarda aparte como PNG.
//!
//! El resto de la aplicación todavía no está llevado a Linux; esto se prueba
//! con los demás tests (ver `platform/mod.rs`).

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::application::ports::ProgramShortcuts;
use crate::domain::program_shortcut::{desktop_entry_text, ShortcutPlace};
use crate::i18n::tr_args;

const ICON_SIZE: u32 = 256;

pub struct DesktopEntryShortcuts {
    /// Nombre que se ve: la instalada y la portable, por separado.
    name: &'static str,
    /// Nombre de los ficheros, sin extensión.
    file_name: &'static str,
    program: PathBuf,
    /// `~/.local/share` (o `XDG_DATA_HOME`).
    data_folder: Option<PathBuf>,
    desktop: Option<PathBuf>,
    icon_rgba: fn(u32) -> Vec<u8>,
}

impl DesktopEntryShortcuts {
    #[cfg_attr(test, allow(dead_code))]
    pub fn for_this_program(icon_rgba: fn(u32) -> Vec<u8>) -> Option<Self> {
        let (name, file_name) =
            if cfg!(feature = "portable") { ("Console Portable", "console-portable") } else { ("Console", "console") };
        Some(Self {
            name,
            file_name,
            program: std::env::current_exe().ok()?,
            data_folder: dirs::data_dir(),
            desktop: dirs::desktop_dir(),
            icon_rgba,
        })
    }

    fn entry_file(&self, place: ShortcutPlace) -> Option<PathBuf> {
        let folder = match place {
            ShortcutPlace::ApplicationsMenu => self.data_folder.as_ref().map(|data| data.join("applications")),
            ShortcutPlace::Desktop => self.desktop.clone(),
        };
        folder.map(|folder| folder.join(format!("{}.desktop", self.file_name)))
    }

    fn icon_file(&self) -> Option<PathBuf> {
        self.data_folder.as_ref().map(|data| data.join("icons").join(format!("{}.png", self.file_name)))
    }

    fn entry_text(&self) -> Option<String> {
        let icon = self.icon_file()?;
        Some(desktop_entry_text(self.name, &self.program.to_string_lossy(), &icon.to_string_lossy()))
    }

    fn write_icon(&self, file: &Path) -> io::Result<()> {
        create_parent_folder(file)?;
        let mut encoder = png::Encoder::new(io::BufWriter::new(fs::File::create(file)?), ICON_SIZE, ICON_SIZE);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header()?;
        writer.write_image_data(&(self.icon_rgba)(ICON_SIZE))?;
        writer.finish()?;
        Ok(())
    }

    fn write_entry(&self, place: ShortcutPlace) -> io::Result<()> {
        let missing_folder = || io::Error::from(io::ErrorKind::NotFound);
        let file = self.entry_file(place).ok_or_else(missing_folder)?;
        self.write_icon(&self.icon_file().ok_or_else(missing_folder)?)?;
        create_parent_folder(&file)?;
        fs::write(&file, self.entry_text().ok_or_else(missing_folder)?)?;
        if place == ShortcutPlace::Desktop {
            allow_launching(&file)?;
        }
        Ok(())
    }

    fn opens_this_program(&self, file: &Path) -> bool {
        let exec_line = |text: &str| text.lines().find(|line| line.starts_with("Exec=")).map(str::to_string);
        let Some(expected) = self.entry_text().as_deref().and_then(exec_line) else { return false };
        fs::read_to_string(file).ok().as_deref().and_then(exec_line) == Some(expected)
    }
}

impl ProgramShortcuts for DesktopEntryShortcuts {
    fn is_enabled(&self, place: ShortcutPlace) -> bool {
        self.entry_file(place).is_some_and(|file| self.opens_this_program(&file))
    }

    fn enable(&self, place: ShortcutPlace) -> Result<(), String> {
        self.write_entry(place).map_err(|error| shortcut_error(&error))
    }

    fn disable(&self, place: ShortcutPlace) -> Result<(), String> {
        let Some(file) = self.entry_file(place).filter(|file| self.opens_this_program(file)) else { return Ok(()) };
        // El icono se queda: puede usarlo el otro acceso directo.
        fs::remove_file(file).map_err(|error| shortcut_error(&error))
    }
}

fn shortcut_error(error: &dyn std::fmt::Display) -> String {
    tr_args("program_shortcut.error", &[("error", &error)])
}

fn create_parent_folder(file: &Path) -> io::Result<()> {
    file.parent().map_or(Ok(()), fs::create_dir_all)
}

/// En el escritorio, un `.desktop` tiene que ser ejecutable y, en GNOME, estar
/// marcado como de confianza.
#[cfg(unix)]
fn allow_launching(file: &Path) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(file, fs::Permissions::from_mode(0o755))?;
    // Si no hay `gio` (no es GNOME), no hace falta.
    let _ = std::process::Command::new("gio").arg("set").arg(file).args(["metadata::trusted", "true"]).status();
    Ok(())
}

#[cfg(not(unix))]
fn allow_launching(_file: &Path) -> io::Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shortcuts_in(folder: &Path, program: &str) -> DesktopEntryShortcuts {
        DesktopEntryShortcuts {
            name: "Console",
            file_name: "console",
            program: PathBuf::from(program),
            data_folder: Some(folder.join("share")),
            desktop: Some(folder.join("desktop")),
            icon_rgba: |size| vec![0; (size * size * 4) as usize],
        }
    }

    #[test]
    fn entries_and_icon_are_created_recognised_and_removed() {
        let folder = std::env::temp_dir().join(format!("console-desktop-entries-{}", std::process::id()));
        let shortcuts = shortcuts_in(&folder, "/opt/console");
        let other = shortcuts_in(&folder, "/usr/bin/other");

        for place in ShortcutPlace::ALL {
            assert!(!shortcuts.is_enabled(place));
            shortcuts.enable(place).unwrap();
            assert!(shortcuts.is_enabled(place));
            assert!(fs::read(shortcuts.icon_file().unwrap()).unwrap().starts_with(b"\x89PNG"));
            other.disable(place).unwrap();
            assert!(shortcuts.is_enabled(place));
            shortcuts.disable(place).unwrap();
            assert!(!shortcuts.entry_file(place).unwrap().exists());
        }
        fs::remove_dir_all(folder).unwrap();
    }
}
