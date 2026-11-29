//! Copia de seguridad de la configuración (comandos, macros, rutas, servidores
//! SSH y ajustes) en la nube. La protege la cuenta en la que se guarda: va sin
//! cifrar aparte, para no tener que recordar otra contraseña.
//!
//! Lo que va por internet tarda: el servicio se clona y se usa desde otro hilo.
//! Escribir una copia restaurada en disco, en cambio, se hace en el de la
//! ventana (`write_snapshot`), porque después hay que recargar lo que se ve.

use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use super::ports::{Clock, CloudAccount, CloudBackupInfo, CloudBackupStorage, SettingsFiles};
use crate::domain::settings_backup::{BackupProblem, SettingsSnapshot, BACKED_UP_FILES};
use crate::i18n::{tr, tr_args};

#[derive(Clone)]
pub struct SettingsBackupService {
    storage: Arc<dyn CloudBackupStorage>,
    files: Arc<dyn SettingsFiles>,
    clock: Arc<dyn Clock + Send + Sync>,
    app_version: String,
}

impl SettingsBackupService {
    pub fn new(
        storage: Arc<dyn CloudBackupStorage>,
            files: Arc<dyn SettingsFiles>,
        clock: Arc<dyn Clock + Send + Sync>,
        app_version: &str,
    ) -> Self {
        Self { storage, files, clock, app_version: app_version.to_string() }
    }

    pub fn account(&self) -> Option<CloudAccount> {
        self.storage.account()
    }

    pub fn connect(&self, cancelled: &AtomicBool) -> Result<CloudAccount, String> {
        self.storage.connect(cancelled)
    }

    pub fn disconnect(&self) -> Result<(), String> {
        self.storage.disconnect()
    }

    pub fn latest_backup(&self) -> Result<Option<CloudBackupInfo>, String> {
        self.storage.latest_backup()
    }

    /// Sube lo que hay ahora en disco en lugar de la copia anterior.
    pub fn back_up(&self) -> Result<CloudBackupInfo, String> {
        let info = CloudBackupInfo { created: self.clock.now().to_string(), app_version: self.app_version.clone() };
        let json = self.current_snapshot()?.to_json(&info.app_version, &info.created);
        self.storage.upload(json.as_bytes(), &info)?;
        Ok(info)
    }

    /// Descarga la copia, sin escribir nada todavía.
    pub fn fetch_backup(&self) -> Result<SettingsSnapshot, String> {
        let contents = self.storage.download()?.ok_or_else(|| tr("backup.error.no_backup"))?;
        let json = String::from_utf8(contents).map_err(|_| tr("backup.error.not_a_backup"))?;
        SettingsSnapshot::from_json(&json).map_err(|problem| match problem {
            BackupProblem::NotABackup => tr("backup.error.not_a_backup"),
            BackupProblem::TooNew => tr("backup.error.too_new"),
        })
    }

    /// Lo que hay ahora en disco, para poder volver a ello si algo falla.
    pub fn current_snapshot(&self) -> Result<SettingsSnapshot, String> {
        BACKED_UP_FILES.iter().try_fold(SettingsSnapshot::default(), |snapshot, name| {
            Ok(match self.files.read(name)? {
                Some(contents) => snapshot.with_file(name, contents),
                None => snapshot,
            })
        })
    }

    /// Deja en disco exactamente lo de la copia: lo que no estaba en ella se borra.
    pub fn write_snapshot(&self, snapshot: &SettingsSnapshot) -> Result<(), String> {
        for name in BACKED_UP_FILES {
            self.files
                .write(name, snapshot.file(name))
                .map_err(|error| tr_args("backup.error.write", &[("error", &error)]))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::Mutex;

    use super::*;
    use crate::domain::local_time::LocalDateTime;

    #[derive(Default)]
    struct FakeCloud {
        backup: Mutex<Option<(Vec<u8>, CloudBackupInfo)>>,
    }

    impl CloudBackupStorage for FakeCloud {
        fn account(&self) -> Option<CloudAccount> {
            Some(CloudAccount { email: Some("yo@example.com".to_string()) })
        }
        fn connect(&self, _: &AtomicBool) -> Result<CloudAccount, String> {
            Ok(self.account().unwrap())
        }
        fn disconnect(&self) -> Result<(), String> {
            Ok(())
        }
        fn latest_backup(&self) -> Result<Option<CloudBackupInfo>, String> {
            Ok(self.backup.lock().unwrap().as_ref().map(|(_, info)| info.clone()))
        }
        fn upload(&self, contents: &[u8], info: &CloudBackupInfo) -> Result<(), String> {
            *self.backup.lock().unwrap() = Some((contents.to_vec(), info.clone()));
            Ok(())
        }
        fn download(&self) -> Result<Option<Vec<u8>>, String> {
            Ok(self.backup.lock().unwrap().as_ref().map(|(contents, _)| contents.clone()))
        }
    }

    #[derive(Default)]
    struct FakeFiles(Mutex<HashMap<String, String>>);

    impl SettingsFiles for FakeFiles {
        fn read(&self, name: &str) -> Result<Option<String>, String> {
            Ok(self.0.lock().unwrap().get(name).cloned())
        }
        fn write(&self, name: &str, contents: Option<&str>) -> Result<(), String> {
            let mut files = self.0.lock().unwrap();
            match contents {
                Some(contents) => files.insert(name.to_string(), contents.to_string()),
                None => files.remove(name),
            };
            Ok(())
        }
    }

    struct FixedClock;

    impl Clock for FixedClock {
        fn now(&self) -> LocalDateTime {
            LocalDateTime { year: 2026, month: 11, day: 29, hour: 18, minute: 30 }
        }
    }

    fn service(files: Arc<FakeFiles>, cloud: Arc<FakeCloud>) -> SettingsBackupService {
        SettingsBackupService::new(cloud, files, Arc::new(FixedClock), "1.2.3")
    }

    fn files_with(entries: &[(&str, &str)]) -> Arc<FakeFiles> {
        let files = FakeFiles::default();
        for (name, contents) in entries {
            files.write(name, Some(contents)).unwrap();
        }
        Arc::new(files)
    }

    #[test]
    fn a_backup_made_on_one_computer_restores_on_another() {
        let cloud = Arc::new(FakeCloud::default());
        let first = files_with(&[("commands.json", "mis comandos"), ("macros.json", "mis macros"), ("tabs/index.json", "pestañas")]);
        let info = service(first, cloud.clone()).back_up().unwrap();
        assert_eq!(info, CloudBackupInfo { created: "29/11/2026 18:30".to_string(), app_version: "1.2.3".to_string() });
        assert_eq!(cloud.latest_backup().unwrap(), Some(info));

        let second = files_with(&[("commands.json", "otros"), ("places.json", "rutas de aquí")]);
        let restorer = service(second.clone(), cloud);
        let snapshot = restorer.fetch_backup().unwrap();
        restorer.write_snapshot(&snapshot).unwrap();

        let restored = second.0.lock().unwrap().clone();
        let expected = HashMap::from([("commands.json".to_string(), "mis comandos".to_string()), ("macros.json".to_string(), "mis macros".to_string())]);
        assert_eq!(restored, expected);
    }

    #[test]
    fn something_that_is_not_a_backup_writes_nothing() {
        let cloud = Arc::new(FakeCloud::default());
        cloud.upload(b"otra cosa", &CloudBackupInfo { created: String::new(), app_version: String::new() }).unwrap();
        let files = files_with(&[("commands.json", "mis comandos")]);

        assert!(service(files.clone(), cloud).fetch_backup().is_err());
        assert_eq!(files.read("commands.json").unwrap().as_deref(), Some("mis comandos"));
    }

    #[test]
    fn without_a_backup_there_is_nothing_to_restore() {
        assert!(service(files_with(&[]), Arc::new(FakeCloud::default())).fetch_backup().is_err());
    }
}
