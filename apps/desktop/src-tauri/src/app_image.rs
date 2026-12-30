//! An AppImage adds its own folders to the variables of the system. A program that received
//! them would load the libraries of this application.

use std::ffi::OsString;
use std::process::Command;

const OWN: [&str; 4] = ["APPDIR", "APPIMAGE", "ARGV0", "OWD"];

/// Starts `command` as if this application was not an AppImage.
pub(crate) fn hide_from(command: &mut Command) {
    for (name, value) in without_app_image(std::env::vars_os()) {
        match value {
            Some(value) => command.env(name, value),
            None => command.env_remove(name),
        };
    }
}

/// The variables that have to change; `None` removes one.
fn without_app_image(
    variables: impl Iterator<Item = (OsString, OsString)>,
) -> Vec<(OsString, Option<OsString>)> {
    let variables = variables.collect::<Vec<_>>();
    let folder = variables
        .iter()
        .find(|(name, _)| name == "APPDIR")
        .and_then(|(_, folder)| folder.to_str())
        .filter(|folder| folder.len() > 1)
        .map(str::to_owned);
    let Some(folder) = folder else {
        return Vec::new();
    };
    let is_own = |path: &str| {
        path.strip_prefix(&folder)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
    };
    let changed = variables.into_iter().filter_map(|(name, value)| {
        if OWN.iter().any(|own| name == *own) {
            return Some((name, None));
        }
        let value = value.to_str()?;
        if !value.split(':').any(is_own) {
            return None;
        }
        let others = value
            .split(':')
            .filter(|path| !path.is_empty() && !is_own(path));
        let others = others.collect::<Vec<_>>().join(":");
        Some((name, (!others.is_empty()).then(|| others.into())))
    });
    changed.collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clean(variables: &[(&str, &str)]) -> Vec<(String, Option<String>)> {
        let variables = variables
            .iter()
            .map(|(name, value)| (OsString::from(name), OsString::from(value)));
        let text = |value: OsString| value.into_string().unwrap();
        without_app_image(variables)
            .into_iter()
            .map(|(name, value)| (text(name), value.map(text)))
            .collect()
    }

    #[test]
    fn a_game_does_not_receive_the_folders_of_the_app_image() {
        let mount = "/tmp/.mount_Moogle";
        let cleaned = clean(&[
            ("APPDIR", mount),
            ("APPIMAGE", "/home/deck/Moogle.AppImage"),
            ("HOME", "/home/deck"),
            ("LD_LIBRARY_PATH", &format!("{mount}/usr/lib::")),
            ("PATH", &format!("{mount}/usr/bin:/usr/local/bin:/usr/bin")),
            ("XDG_DATA_DIRS", &format!("{mount}/usr/share:/usr/share")),
            ("OTHER", "/tmp/.mount_MoogleOther/lib"),
        ]);
        let expected = [
            ("APPDIR", None),
            ("APPIMAGE", None),
            ("LD_LIBRARY_PATH", None),
            ("PATH", Some("/usr/local/bin:/usr/bin")),
            ("XDG_DATA_DIRS", Some("/usr/share")),
        ];
        let expected = expected.map(|(name, value)| (name.to_owned(), value.map(str::to_owned)));
        assert_eq!(cleaned, expected);
    }

    #[test]
    fn nothing_changes_outside_an_app_image() {
        assert!(clean(&[("PATH", "/usr/bin"), ("LD_LIBRARY_PATH", "/opt/lib")]).is_empty());
    }
}
