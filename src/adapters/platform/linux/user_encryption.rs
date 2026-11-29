//! En Linux no hay DPAPI: se guarda una clave al azar en el llavero del sistema
//! (Secret Service: GNOME Keyring, KWallet...) y, si no hay llavero, se pide
//! una contraseña como en la portable. Las reglas, en `domain/data_key.rs`.

use std::fs;
use std::io::Read;
use std::path::Path;
use std::sync::Arc;

use keyring::{Entry, Error};
use zeroize::Zeroizing;

use crate::adapters::file_cipher::UserEncryption;
use crate::adapters::password_cipher::{KeyringCipher, PasswordKeyFile, KEYRING_FILE_MARK};
use crate::domain::data_key::{choose_key_source, KeySource, Keyring, SavedData};

const KEYRING_SERVICE: &str = "console";
const KEYRING_ENTRY: &str = "data-key";

pub fn user_encryption(data_folder: &Path) -> UserEncryption {
    let saved = SavedData {
        has_password: PasswordKeyFile::in_folder(data_folder).exists(),
        has_files_encrypted_with_keyring: has_keyring_files(data_folder),
    };
    // Con contraseña no se molesta al llavero (podría pedir que se desbloquee).
    let (keyring, key) = if saved.has_password { (Keyring::Unavailable, None) } else { read_key() };
    match choose_key_source(saved, keyring) {
        KeySource::Password => UserEncryption::AskPassword,
        KeySource::KeyInKeyring => match key.and_then(|key| KeyringCipher::from_key(&key)) {
            Some(cipher) => UserEncryption::Ready(Arc::new(cipher)),
            None => UserEncryption::Unavailable,
        },
        KeySource::NewKeyInKeyring => match create_key().and_then(|key| KeyringCipher::from_key(&key)) {
            Some(cipher) => UserEncryption::Ready(Arc::new(cipher)),
            // El llavero no la guarda: mejor una contraseña.
            None => UserEncryption::AskPassword,
        },
        KeySource::Missing => UserEncryption::Unavailable,
    }
}

fn entry() -> Option<Entry> {
    Entry::new(KEYRING_SERVICE, KEYRING_ENTRY).ok()
}

fn read_key() -> (Keyring, Option<Zeroizing<Vec<u8>>>) {
    match entry().map(|entry| entry.get_secret()) {
        Some(Ok(key)) => (Keyring::HasKey, Some(Zeroizing::new(key))),
        Some(Err(Error::NoEntry)) => (Keyring::Empty, None),
        _ => (Keyring::Unavailable, None),
    }
}

/// Se vuelve a leer: solo vale si el llavero de verdad la ha guardado.
fn create_key() -> Option<Zeroizing<Vec<u8>>> {
    let key = KeyringCipher::new_key();
    entry()?.set_secret(&key).ok()?;
    let stored = Zeroizing::new(entry()?.get_secret().ok()?);
    (*stored == *key).then_some(stored)
}

/// Si hay algún fichero (también en `tabs`) cifrado con la clave del llavero.
fn has_keyring_files(data_folder: &Path) -> bool {
    [data_folder.to_path_buf(), data_folder.join("tabs")].iter().any(|folder| {
        let Ok(entries) = fs::read_dir(folder) else { return false };
        entries.filter_map(Result::ok).any(|entry| starts_with_mark(&entry.path()))
    })
}

fn starts_with_mark(file: &Path) -> bool {
    let mut start = vec![0; KEYRING_FILE_MARK.len()];
    fs::File::open(file).and_then(|mut file| file.read_exact(&mut start)).is_ok() && start == KEYRING_FILE_MARK
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_encrypted_with_the_keyring_are_found_also_among_the_tabs() {
        let folder = std::env::temp_dir().join(format!("console-tests-keyring-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(folder.join("tabs")).unwrap();
        fs::write(folder.join("settings.json"), "texto antiguo").unwrap();
        assert!(!has_keyring_files(&folder));
        fs::write(folder.join("tabs").join("1.journal"), [KEYRING_FILE_MARK, b"datos"].concat()).unwrap();
        assert!(has_keyring_files(&folder));
        let _ = fs::remove_dir_all(folder);
    }

    /// Usa el llavero de verdad de quien lo ejecuta: `cargo test -- --ignored keyring`.
    #[test]
    #[ignore]
    fn the_key_kept_in_the_real_keyring_opens_what_it_encrypted() {
        let folder = std::env::temp_dir().join(format!("console-tests-real-keyring-{}", std::process::id()));
        let UserEncryption::Ready(first) = user_encryption(&folder) else { panic!("no hay llavero") };
        let encrypted = first.encrypt(b"comandos").unwrap();
        let UserEncryption::Ready(second) = user_encryption(&folder) else { panic!("no se recupera la clave") };
        assert_eq!(second.decrypt(&encrypted).unwrap(), b"comandos");
        assert_eq!(second.file_mark(), KEYRING_FILE_MARK);
    }
}
