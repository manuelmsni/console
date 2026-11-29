use std::process::{Command, Stdio};
use std::thread;

use crate::application::ports::WebBrowser;
use crate::i18n::tr_args;

/// Abre las direcciones con el navegador predeterminado (`xdg-open`).
pub struct LinuxWebBrowser;

impl WebBrowser for LinuxWebBrowser {
    fn open(&self, url: &str) -> Result<(), String> {
        // Por seguridad solo se abren direcciones web, nunca programas ni ficheros.
        if !(url.starts_with("https://") || url.starts_with("http://")) {
            return Err(tr_args("links.error.open", &[("url", &url), ("error", &"not a web address")]));
        }
        let mut child = Command::new("xdg-open")
            .arg(url)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|error| tr_args("links.error.open", &[("url", &url), ("error", &error)]))?;
        // Recogerlo al terminar, para que no quede como proceso zombi.
        thread::spawn(move || child.wait());
        Ok(())
    }
}
