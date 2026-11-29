//! Cómo se cifran los ficheros que guarda la aplicación. Hay dos formas:
//!
//! - Instalada: con la cuenta del usuario del sistema (en Windows, DPAPI). No
//!   hay contraseña, pero los ficheros solo sirven en ese equipo y con ese usuario.
//! - Portable: con una contraseña que pone el usuario (ver `password_cipher`).
//!   Los ficheros sirven en cualquier equipo, sabiendo la contraseña.

pub trait FileCipher: Send + Sync {
    /// Lo que va al principio de cada fichero cifrado así, para reconocerlo.
    fn file_mark(&self) -> &'static [u8];
    fn encrypt(&self, plain: &[u8]) -> Result<Vec<u8>, String>;
    fn decrypt(&self, encrypted: &[u8]) -> Result<Vec<u8>, String>;
}

/// Cómo cifra la versión instalada en este equipo.
#[cfg(not(feature = "portable"))]
pub enum UserEncryption {
    /// Con la cuenta del usuario, sin preguntar nada.
    Ready(std::sync::Arc<dyn FileCipher>),
    /// No hay llavero: con contraseña, como la portable.
    #[cfg(not(windows))]
    AskPassword,
    /// Hay datos cifrados y no se puede conseguir su clave: no tocar nada.
    #[cfg(not(windows))]
    Unavailable,
}
