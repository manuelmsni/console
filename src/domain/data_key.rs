//! De dónde sale la clave de la versión instalada donde no la da el sistema
//! sin más (Linux): del llavero o de una contraseña. La regla que manda es no
//! dejar nunca sin poder leer lo que ya está guardado.

/// Lo que contesta el llavero del sistema.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Keyring {
    HasKey,
    Empty,
    /// No hay llavero, o no se puede abrir.
    Unavailable,
}

/// Lo que ya hay en la carpeta de datos.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SavedData {
    pub has_password: bool,
    pub has_files_encrypted_with_keyring: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeySource {
    Password,
    KeyInKeyring,
    NewKeyInKeyring,
    /// Hay datos que solo abre la clave del llavero y no se tiene: no tocar nada.
    Missing,
}

pub fn choose_key_source(saved: SavedData, keyring: Keyring) -> KeySource {
    if saved.has_password {
        return KeySource::Password;
    }
    match (keyring, saved.has_files_encrypted_with_keyring) {
        (Keyring::HasKey, _) => KeySource::KeyInKeyring,
        (_, true) => KeySource::Missing,
        (Keyring::Empty, false) => KeySource::NewKeyInKeyring,
        (Keyring::Unavailable, false) => KeySource::Password,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOTHING: SavedData = SavedData { has_password: false, has_files_encrypted_with_keyring: false };
    const WITH_PASSWORD: SavedData = SavedData { has_password: true, has_files_encrypted_with_keyring: false };
    const WITH_KEYRING_FILES: SavedData = SavedData { has_password: false, has_files_encrypted_with_keyring: true };

    #[test]
    fn the_first_time_uses_the_keyring_and_without_one_a_password() {
        assert_eq!(choose_key_source(NOTHING, Keyring::Empty), KeySource::NewKeyInKeyring);
        assert_eq!(choose_key_source(NOTHING, Keyring::Unavailable), KeySource::Password);
        assert_eq!(choose_key_source(NOTHING, Keyring::HasKey), KeySource::KeyInKeyring);
    }

    #[test]
    fn once_there_is_a_password_it_keeps_being_used() {
        for keyring in [Keyring::HasKey, Keyring::Empty, Keyring::Unavailable] {
            assert_eq!(choose_key_source(WITH_PASSWORD, keyring), KeySource::Password);
        }
    }

    #[test]
    fn data_from_the_keyring_is_never_replaced_with_a_new_key() {
        assert_eq!(choose_key_source(WITH_KEYRING_FILES, Keyring::HasKey), KeySource::KeyInKeyring);
        assert_eq!(choose_key_source(WITH_KEYRING_FILES, Keyring::Empty), KeySource::Missing);
        assert_eq!(choose_key_source(WITH_KEYRING_FILES, Keyring::Unavailable), KeySource::Missing);
    }
}
