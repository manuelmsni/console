//! Pendiente: en Linux no hay DPAPI y falta decidir de dónde sale la clave de
//! la versión instalada. Hasta entonces se niega a cifrar, para que no se
//! guarde nada sin cifrar. La portable (con contraseña) no usa esto.

use crate::adapters::file_cipher::FileCipher;
use crate::i18n::tr;

const FILE_MARK: &[u8] = b"CONSOLE-UNAVAILABLE-1\n";

pub struct UnavailableUserCipher;

impl FileCipher for UnavailableUserCipher {
    fn file_mark(&self) -> &'static [u8] {
        FILE_MARK
    }

    fn encrypt(&self, _plain: &[u8]) -> Result<Vec<u8>, String> {
        Err(tr("encryption.error.not_available"))
    }

    fn decrypt(&self, _encrypted: &[u8]) -> Result<Vec<u8>, String> {
        Err(tr("encryption.error.not_available"))
    }
}
