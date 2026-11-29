//! Los ficheros de la configuración de la carpeta de datos, para hacer y
//! restaurar copias de seguridad: se leen descifrados y se escriben cifrados,
//! como los guarda la app.

use super::data_folder::{remove_if_exists, DataFolder};
use crate::application::ports::SettingsFiles;

pub struct DataFolderSettingsFiles {
    data: DataFolder,
}

impl DataFolderSettingsFiles {
    pub fn in_folder(data: &DataFolder) -> Self {
        Self { data: data.clone() }
    }
}

impl SettingsFiles for DataFolderSettingsFiles {
    fn read(&self, name: &str) -> Result<Option<String>, String> {
        self.data.file(name).read_if_exists()
    }

    fn write(&self, name: &str, contents: Option<&str>) -> Result<(), String> {
        let file = self.data.file(name);
        match contents {
            Some(contents) => file.write_atomically(contents),
            None => remove_if_exists(file.path()),
        }
    }
}
