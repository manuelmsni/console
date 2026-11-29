use std::path::Path;

use crate::domain::shell_profile::ShellProfile;

/// Las terminales que se ofrecen, por orden de preferencia.
const OFFERED_SHELLS: [&str; 3] = ["bash", "zsh", "fish"];

/// La primera es la principal: la del usuario (`$SHELL`) si es de las ofrecidas.
pub fn available_shell_profiles() -> Vec<ShellProfile> {
    let listed = std::fs::read_to_string("/etc/shells").unwrap_or_default();
    let user_shell = std::env::var("SHELL").unwrap_or_default();
    profiles_from(&listed, &user_shell, |path| Path::new(path).exists())
}

/// `/etc/shells` repite cada una en `/bin` y `/usr/bin`: se queda una por nombre.
fn profiles_from(listed: &str, user_shell: &str, exists: impl Fn(&str) -> bool) -> Vec<ShellProfile> {
    let paths: Vec<&str> = std::iter::once(user_shell)
        .chain(listed.lines())
        .map(str::trim)
        .filter(|line| line.starts_with('/') && exists(line))
        .collect();
    let name_of = |path: &str| path.rsplit('/').next().unwrap_or_default().to_string();
    let user_shell_name = name_of(user_shell);

    let mut names: Vec<&str> = OFFERED_SHELLS.to_vec();
    names.sort_by_key(|name| *name != user_shell_name);
    let profiles: Vec<ShellProfile> = names
        .into_iter()
        .filter_map(|name| paths.iter().find(|path| name_of(path) == name).map(|path| ShellProfile::new(name, path, &[])))
        .collect();
    // Siempre tiene que haber al menos una.
    if profiles.is_empty() {
        vec![ShellProfile::new("sh", "/bin/sh", &[])]
    } else {
        profiles
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LISTED: &str = "# shells\n/bin/sh\n/bin/bash\n/usr/bin/bash\n/usr/bin/fish\n/bin/zsh\n";

    fn names(profiles: &[ShellProfile]) -> Vec<&str> {
        profiles.iter().map(|profile| profile.display_name.as_str()).collect()
    }

    #[test]
    fn each_offered_shell_appears_once_and_the_users_goes_first() {
        let profiles = profiles_from(LISTED, "/usr/bin/zsh", |_| true);
        assert_eq!(names(&profiles), ["zsh", "bash", "fish"]);
        assert_eq!(profiles[0].program, "/usr/bin/zsh");
    }

    #[test]
    fn shells_that_are_not_installed_are_left_out() {
        let profiles = profiles_from(LISTED, "", |path| path.ends_with("bash"));
        assert_eq!(names(&profiles), ["bash"]);
    }

    #[test]
    fn there_is_always_a_shell() {
        assert_eq!(names(&profiles_from("", "", |_| true)), ["sh"]);
    }
}
