//! La copia de seguridad de la configuración: qué ficheros entran y cómo se
//! empaquetan antes de subirla.
//!
//! Se guarda el contenido de cada fichero tal cual (su JSON con su propia
//! versión), no las estructuras del programa: así, una versión nueva de la app
//! sabe leer una copia hecha con una anterior, igual que lee sus ficheros.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Lo que entra en la copia. No entran las pestañas (su historial puede ser
/// enorme y tener cosas delicadas) ni las claves SSH, que nunca salen del equipo.
pub const BACKED_UP_FILES: [&str; 5] = ["commands.json", "macros.json", "places.json", "settings.json", "ssh_servers.json"];

const FORMAT_VERSION: u32 = 1;

/// El contenido de los ficheros de la configuración en un momento dado. Un
/// fichero que no está es que no existía (se usará lo de serie).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SettingsSnapshot {
    files: BTreeMap<String, String>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum BackupProblem {
    /// No es una copia de la app, o está dañada.
    NotABackup,
    /// La hizo una versión más nueva de la app, con un formato que esta no conoce.
    TooNew,
}

#[derive(Serialize, Deserialize)]
struct StoredBackup {
    format: u32,
    app_version: String,
    created: String,
    files: BTreeMap<String, String>,
}

impl SettingsSnapshot {
    /// Solo se guardan los ficheros de `BACKED_UP_FILES`; cualquier otro nombre se ignora.
    pub fn with_file(mut self, name: &str, contents: String) -> Self {
        if BACKED_UP_FILES.contains(&name) {
            self.files.insert(name.to_string(), contents);
        }
        self
    }

    /// `None` si en la copia no estaba ese fichero.
    pub fn file(&self, name: &str) -> Option<&str> {
        self.files.get(name).map(String::as_str)
    }

    /// `created`: cuándo se hizo, para mostrarlo; `app_version`: qué versión la hizo.
    pub fn to_json(&self, app_version: &str, created: &str) -> String {
        let stored = StoredBackup {
            format: FORMAT_VERSION,
            app_version: app_version.to_string(),
            created: created.to_string(),
            files: self.files.clone(),
        };
        serde_json::to_string(&stored).expect("un mapa de textos siempre se puede convertir en JSON")
    }

    /// Un nombre de fichero desconocido en la copia se descarta: nunca se
    /// escribe en disco nada que no sea uno de los ficheros de la configuración.
    pub fn from_json(json: &str) -> Result<Self, BackupProblem> {
        let stored: StoredBackup = serde_json::from_str(json).map_err(|_| BackupProblem::NotABackup)?;
        if stored.format > FORMAT_VERSION {
            return Err(BackupProblem::TooNew);
        }
        Ok(stored.files.into_iter().fold(Self::default(), |snapshot, (name, contents)| snapshot.with_file(&name, contents)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_snapshot_goes_and_comes_back() {
        let snapshot = SettingsSnapshot::default()
            .with_file("commands.json", "{\"version\":1}".to_string())
            .with_file("macros.json", "[]".to_string());

        let restored = SettingsSnapshot::from_json(&snapshot.to_json("1.2.3", "29/11/2026 18:30")).unwrap();

        assert_eq!(restored, snapshot);
        assert_eq!(restored.file("commands.json"), Some("{\"version\":1}"));
        assert_eq!(restored.file("settings.json"), None);
    }

    #[test]
    fn only_configuration_files_are_kept() {
        let snapshot = SettingsSnapshot::default().with_file("tabs/index.json", "x".to_string());
        assert_eq!(snapshot, SettingsSnapshot::default());

        let json = r#"{"format":1,"app_version":"1.0.0","created":"","files":{"../../evil.exe":"x","places.json":"[]"}}"#;
        let restored = SettingsSnapshot::from_json(json).unwrap();
        assert_eq!(restored, SettingsSnapshot::default().with_file("places.json", "[]".to_string()));
    }

    #[test]
    fn a_newer_format_or_something_else_is_rejected() {
        let newer = r#"{"format":2,"app_version":"9.0.0","created":"","files":{}}"#;
        assert_eq!(SettingsSnapshot::from_json(newer), Err(BackupProblem::TooNew));
        assert_eq!(SettingsSnapshot::from_json("no es json"), Err(BackupProblem::NotABackup));
    }
}
