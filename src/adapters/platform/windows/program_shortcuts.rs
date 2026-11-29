//! Accesos directos (`.lnk`) en el menú Inicio y en el escritorio del usuario,
//! creados con la interfaz `IShellLink` de Windows. El icono se indica
//! expresamente: es el que lleva dentro el `.exe`.

use std::path::{Path, PathBuf};

use windows::core::{Interface, HSTRING};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, IPersistFile, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, STGM_READ,
};
use windows::Win32::UI::Shell::{IShellLinkW, SHChangeNotify, ShellLink, SHCNE_CREATE, SHCNE_DELETE, SHCNE_ID, SHCNF_PATHW};

use crate::application::ports::ProgramShortcuts;
use crate::domain::program_shortcut::ShortcutPlace;
use crate::i18n::tr_args;

pub struct WindowsShortcuts {
    /// Nombre del acceso directo: la instalada y la portable, por separado.
    name: &'static str,
    program: PathBuf,
    applications_menu: Option<PathBuf>,
    desktop: Option<PathBuf>,
}

impl WindowsShortcuts {
    /// `None` si no se sabe dónde está el programa. El icono no hace falta: va en el `.exe`.
    pub fn for_this_program(_icon_rgba: fn(u32) -> Vec<u8>) -> Option<Self> {
        Some(Self {
            name: if cfg!(feature = "portable") { "Console Portable" } else { "Console" },
            program: std::env::current_exe().ok()?,
            applications_menu: dirs::data_dir().map(|data| data.join(r"Microsoft\Windows\Start Menu\Programs")),
            // La carpeta de verdad, aunque esté movida (OneDrive, por ejemplo).
            desktop: dirs::desktop_dir(),
        })
    }

    fn shortcut_file(&self, place: ShortcutPlace) -> Option<PathBuf> {
        let folder = match place {
            ShortcutPlace::ApplicationsMenu => &self.applications_menu,
            ShortcutPlace::Desktop => &self.desktop,
        };
        folder.as_ref().map(|folder| folder.join(format!("{}.lnk", self.name)))
    }

    fn create(&self, file: &Path) -> windows::core::Result<()> {
        let program = HSTRING::from(self.program.as_os_str());
        with_shell_link(|link| {
            // Seguro: las cadenas viven durante las llamadas.
            unsafe {
                link.SetPath(&program)?;
                if let Some(folder) = self.program.parent() {
                    link.SetWorkingDirectory(&HSTRING::from(folder.as_os_str()))?;
                }
                link.SetIconLocation(&program, 0)?;
                link.cast::<IPersistFile>()?.Save(&HSTRING::from(file.as_os_str()), true)
            }
        })
    }

    fn opens_this_program(&self, file: &Path) -> bool {
        file.is_file()
            && target_of(file).is_ok_and(|target| target.to_lowercase() == self.program.to_string_lossy().to_lowercase())
    }
}

impl ProgramShortcuts for WindowsShortcuts {
    fn is_enabled(&self, place: ShortcutPlace) -> bool {
        self.shortcut_file(place).is_some_and(|file| self.opens_this_program(&file))
    }

    fn enable(&self, place: ShortcutPlace) -> Result<(), String> {
        let file = self.shortcut_file(place).ok_or_else(|| shortcut_error(&std::io::Error::from(std::io::ErrorKind::NotFound)))?;
        if let Some(folder) = file.parent() {
            std::fs::create_dir_all(folder).map_err(|error| shortcut_error(&error))?;
        }
        self.create(&file).map_err(|error| shortcut_error(&error))?;
        // Para que el Explorador lo pinte ya.
        notify_shell(SHCNE_CREATE, &file);
        Ok(())
    }

    fn disable(&self, place: ShortcutPlace) -> Result<(), String> {
        let Some(file) = self.shortcut_file(place).filter(|file| self.opens_this_program(file)) else { return Ok(()) };
        std::fs::remove_file(&file).map_err(|error| shortcut_error(&error))?;
        notify_shell(SHCNE_DELETE, &file);
        Ok(())
    }
}

fn shortcut_error(error: &dyn std::fmt::Display) -> String {
    tr_args("program_shortcut.error", &[("error", &error)])
}

/// Prepara COM en este hilo, crea un `ShellLink` vacío y lo suelta al terminar.
fn with_shell_link<T>(use_link: impl FnOnce(&IShellLinkW) -> windows::core::Result<T>) -> windows::core::Result<T> {
    // Seguro: cada inicialización que sale bien se deshace, ya soltado el
    // enlace; si el hilo ya estaba en otro modo de COM, sirve igual.
    unsafe {
        let initialization = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let result = CoCreateInstance::<_, IShellLinkW>(&ShellLink, None, CLSCTX_INPROC_SERVER).and_then(|link| use_link(&link));
        if initialization.is_ok() {
            CoUninitialize();
        }
        result
    }
}

/// El programa que abre un `.lnk`.
fn target_of(file: &Path) -> windows::core::Result<String> {
    with_shell_link(|link| {
        let mut target = [0u16; 1024];
        // Seguro: el búfer mide lo que se le pasa a Windows.
        unsafe {
            link.cast::<IPersistFile>()?.Load(&HSTRING::from(file.as_os_str()), STGM_READ)?;
            link.GetPath(&mut target, std::ptr::null_mut(), 0)?;
        }
        let length = target.iter().position(|&unit| unit == 0).unwrap_or(target.len());
        Ok(String::from_utf16_lossy(&target[..length]))
    })
}

fn notify_shell(event: SHCNE_ID, file: &Path) {
    let path = HSTRING::from(file.as_os_str());
    // Seguro: la ruta termina en 0 y vive durante la llamada.
    unsafe {
        SHChangeNotify(event, SHCNF_PATHW, Some(path.as_ptr().cast()), None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// En carpetas de prueba: no toca el menú Inicio ni el escritorio de verdad.
    fn shortcuts_in(folder: &Path, program: &Path) -> WindowsShortcuts {
        WindowsShortcuts {
            name: "Console",
            program: program.to_path_buf(),
            applications_menu: Some(folder.join("menu")),
            desktop: Some(folder.join("desktop")),
        }
    }

    #[test]
    fn shortcuts_are_created_recognised_and_removed() {
        let folder = std::env::temp_dir().join(format!("console-shortcuts-{} ñ", std::process::id()));
        let program = std::env::current_exe().unwrap();
        let shortcuts = shortcuts_in(&folder, &program);
        let other = shortcuts_in(&folder, Path::new(r"C:\Windows\System32\cmd.exe"));

        for place in ShortcutPlace::ALL {
            assert!(!shortcuts.is_enabled(place));
            shortcuts.enable(place).unwrap();
            assert!(shortcuts.is_enabled(place));
            // El de otro programa ni cuenta como propio ni se borra.
            assert!(!other.is_enabled(place));
            other.disable(place).unwrap();
            assert!(shortcuts.is_enabled(place));
            shortcuts.disable(place).unwrap();
            assert!(!shortcuts.shortcut_file(place).unwrap().exists());
        }
        std::fs::remove_dir_all(folder).unwrap();
    }
}
