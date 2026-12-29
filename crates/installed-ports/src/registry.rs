//! The list of installed programs of Windows.

use std::path::PathBuf;
use winreg::RegKey;
use winreg::enums::{
    HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_32KEY, KEY_WOW64_64KEY,
};

use super::Program;

const PROGRAMS: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall";
const MAX_PATH_BYTES: usize = 4096;

/// Looks for a program installed for this person, and then for everybody.
pub(super) fn program(key: &str) -> Option<Program> {
    let path = format!("{PROGRAMS}\\{key}");
    [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE]
        .into_iter()
        .flat_map(|place| [KEY_WOW64_64KEY, KEY_WOW64_32KEY].map(|view| (place, view)))
        .find_map(|(place, view)| {
            let key = RegKey::predef(place)
                .open_subkey_with_flags(&path, KEY_READ | view)
                .ok()?;
            let folder = key.get_value::<String, _>("InstallLocation").ok()?;
            let folder = folder.trim();
            (!folder.is_empty() && folder.len() <= MAX_PATH_BYTES).then(|| Program {
                folder: PathBuf::from(folder),
                version: key.get_value("DisplayVersion").unwrap_or_default(),
            })
        })
}
