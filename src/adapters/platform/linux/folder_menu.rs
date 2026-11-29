use crate::application::ports::FolderContextMenu;

/// "Abrir Console aquí" depende de cada gestor de archivos: de momento no se ofrece.
pub struct NoFolderMenu;

impl NoFolderMenu {
    pub fn for_this_program() -> Option<Self> {
        None
    }
}

impl FolderContextMenu for NoFolderMenu {
    fn is_enabled(&self) -> bool {
        false
    }

    fn enable(&self, _label: &str) -> Result<(), String> {
        Ok(())
    }

    fn disable(&self) -> Result<(), String> {
        Ok(())
    }
}
