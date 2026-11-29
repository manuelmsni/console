/// El idioma de la sesión, como código de dos letras (`es`, `en`...). Vacío si
/// no se sabe. Mandan las variables en el orden que marca POSIX.
pub fn linux_display_language() -> String {
    let locale = ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .filter_map(|name| std::env::var(name).ok())
        .find(|value| !value.is_empty())
        .unwrap_or_default();
    language_of_locale(&locale)
}

/// `es_ES.UTF-8` → `es`. `C` y `POSIX` no son idiomas.
fn language_of_locale(locale: &str) -> String {
    let language = locale.split(['_', '.', '@']).next().unwrap_or_default();
    match language {
        "C" | "POSIX" => String::new(),
        _ => language.to_lowercase(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_language_is_the_first_part_of_the_locale() {
        assert_eq!(language_of_locale("es_ES.UTF-8"), "es");
        assert_eq!(language_of_locale("fr"), "fr");
        assert_eq!(language_of_locale("C.UTF-8"), "");
        assert_eq!(language_of_locale(""), "");
    }
}
