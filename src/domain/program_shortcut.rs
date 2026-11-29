//! Accesos directos al programa: dónde se pueden poner y el contenido del
//! fichero `.desktop` con el que se hacen en Linux.

/// Sitios donde se puede poner un acceso directo.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ShortcutPlace {
    /// El menú Inicio de Windows o el menú de aplicaciones de Linux.
    ApplicationsMenu,
    Desktop,
}

impl ShortcutPlace {
    pub const ALL: [ShortcutPlace; 2] = [ShortcutPlace::ApplicationsMenu, ShortcutPlace::Desktop];
}

/// Un fichero `.desktop` (especificación de freedesktop.org) que abre `program`.
#[cfg_attr(not(any(test, target_os = "linux")), allow(dead_code))]
pub fn desktop_entry_text(name: &str, program: &str, icon: &str) -> String {
    format!(
        "[Desktop Entry]\nType=Application\nVersion=1.0\nName={}\nExec={}\nIcon={}\nTerminal=false\nCategories=System;TerminalEmulator;\n",
        escaped_value(name),
        escaped_value(&quoted_argument(program)),
        escaped_value(icon),
    )
}

/// Un argumento de `Exec`: entre comillas, por si la ruta lleva espacios.
#[cfg_attr(not(any(test, target_os = "linux")), allow(dead_code))]
fn quoted_argument(argument: &str) -> String {
    let mut quoted = String::from("\"");
    for character in argument.chars() {
        match character {
            '"' | '`' | '$' | '\\' => quoted.extend(['\\', character]),
            // `%` empieza un código de campo; doble es un `%` normal.
            '%' => quoted.push_str("%%"),
            other => quoted.push(other),
        }
    }
    quoted.push('"');
    quoted
}

/// Los valores del fichero no admiten saltos de línea y `\` escapa.
#[cfg_attr(not(any(test, target_os = "linux")), allow(dead_code))]
fn escaped_value(value: &str) -> String {
    value.replace('\\', r"\\").replace('\n', r"\n").replace('\r', r"\r")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_desktop_entry_opens_the_program_with_its_icon() {
        let entry = desktop_entry_text("Console", "/opt/my apps/console", "/home/ana/icon.png");
        assert!(entry.starts_with("[Desktop Entry]\n"));
        assert!(entry.contains("\nName=Console\n"));
        assert!(entry.contains("\nExec=\"/opt/my apps/console\"\n"));
        assert!(entry.contains("\nIcon=/home/ana/icon.png\n"));
        assert!(entry.contains("\nTerminal=false\n"));
    }

    #[test]
    fn special_characters_in_the_path_are_escaped() {
        let entry = desktop_entry_text("Console", "/a$b/100%/console", "icon");
        assert!(entry.contains("\nExec=\"/a\\\\$b/100%%/console\"\n"), "{entry}");
    }
}
