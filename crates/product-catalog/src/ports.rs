//! What a mod can change in the games whose mods are loose files: the PC ports of 358/2 Days and
//! coded, and Melody of Memory.

pub const DAYS_PORT: &str = "kh-358-2-days-port";
pub const CODED_PORT: &str = "kh-coded";
pub const MELODY: &str = "kh-melody-of-memory";

/// 358/2 Days has a folder for its mods. Each one is a folder inside.
pub const DAYS_MODS: &str = "mods";
/// The folders of coded that a mod can change.
pub const CODED_FOLDERS: [&str; 5] = ["data", "fonts", "hd", "lang", "sd"];
/// Where Melody of Memory has its files. The mods do not say this part.
pub const MELODY_FILES: &str = "KINGDOM HEARTS Melody of Memory_Data/StreamingAssets";
/// The folders of Melody of Memory that a mod can change.
pub const MELODY_FOLDERS: [&str; 5] = ["AssetBundles", "Data", "Japan", "Sead", "World"];
/// Where coded keeps the munny and the things that the player bought.
const CODED_SAVED_GAME: &str = "sd/offline0.txt";
const PROGRAMS: [&str; 15] = [
    "bat", "class", "cmd", "com", "dll", "dylib", "exe", "jar", "lnk", "msi", "ps1", "scr", "sh",
    "so", "vbs",
];
/// Texts that are only for the person who downloads the mod.
const NOTES: [&str; 6] = [
    "readme",
    "license",
    "licence",
    "credits",
    "changelog",
    "leeme",
];
/// How the folders of the mods that this application installs end: `Name (Moogle 1A2B)`.
const MARK: &str = " (Moogle ";
const MARK_DIGITS: usize = 4;

#[must_use]
pub fn has_loose_files(game: &str) -> bool {
    [DAYS_PORT, CODED_PORT, MELODY].contains(&game)
}

/// What to do with a file of a mod.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PortFile {
    Install,
    /// It could run anything, so it stays out.
    Program,
    SavedGame,
    /// The game does not read it.
    Unused,
}

/// `file` is a path inside the mod, with forward slashes.
#[must_use]
pub fn port_file(game: &str, file: &str) -> PortFile {
    let file = file.to_ascii_lowercase();
    let folder = file.split_once('/').map(|(folder, _)| folder);
    let extension = file.rsplit_once('.').map(|(_, extension)| extension);
    let is_program = extension.is_some_and(|name| PROGRAMS.contains(&name));
    if game == CODED_PORT {
        return match folder {
            Some(folder) if CODED_FOLDERS.contains(&folder) => match file.as_str() {
                CODED_SAVED_GAME => PortFile::SavedGame,
                _ if is_program => PortFile::Program,
                _ => PortFile::Install,
            },
            _ => PortFile::Unused,
        };
    }
    if game == MELODY {
        return match folder {
            Some(folder) if melody_folder(folder).is_some() => {
                if is_program {
                    PortFile::Program
                } else {
                    PortFile::Install
                }
            }
            _ => PortFile::Unused,
        };
    }
    match folder {
        // The game only loads its libraries when the player allows them in its menu.
        Some("native") if extension == Some("dll") => PortFile::Install,
        _ if is_program => PortFile::Program,
        Some(_) => PortFile::Install,
        None if NOTES.iter().any(|name| file.starts_with(name)) => PortFile::Unused,
        None if matches!(extension, Some("ini" | "txt")) => PortFile::Install,
        None => PortFile::Unused,
    }
}

/// The name that Melody of Memory gives to one of its folders.
#[must_use]
pub fn melody_folder(name: &str) -> Option<&'static str> {
    let mut folders = MELODY_FOLDERS.into_iter();
    folders.find(|folder| folder.eq_ignore_ascii_case(name))
}

/// The folder of one of our mods in 358/2 Days. `number` keeps two mods apart.
#[must_use]
pub fn days_mod_folder(name: &str, number: u16) -> String {
    format!("{name}{MARK}{number:04X})")
}

/// Whether this application made that folder. The player has others there.
#[must_use]
pub fn is_days_mod_folder(folder: &str) -> bool {
    let Some((name, end)) = folder.rsplit_once(MARK) else {
        return false;
    };
    let digits = end.strip_suffix(')').unwrap_or_default();
    !name.is_empty()
        && digits.len() == MARK_DIGITS
        && digits.bytes().all(|byte| byte.is_ascii_hexdigit())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn programs_and_saved_games_stay_out() {
        for (game, file, expected) in [
            (CODED_PORT, "sd/A0000001.TXT", PortFile::Install),
            (CODED_PORT, "sd/OFFLINE0.TXT", PortFile::SavedGame),
            (CODED_PORT, "lang/run.EXE", PortFile::Program),
            (CODED_PORT, "settings.properties", PortFile::Unused),
            (CODED_PORT, "app/game.jar", PortFile::Unused),
            (MELODY, "assetbundles/scenes/title", PortFile::Install),
            (MELODY, "Sead/bgm/song.bytes", PortFile::Install),
            (MELODY, "Sead/run.exe", PortFile::Program),
            (MELODY, "readme.txt", PortFile::Unused),
            (DAYS_PORT, "mod.ini", PortFile::Install),
            (DAYS_PORT, "README.txt", PortFile::Unused),
            (DAYS_PORT, "preview.png", PortFile::Unused),
            (DAYS_PORT, "native/plugin.dll", PortFile::Install),
            (DAYS_PORT, "native/setup.exe", PortFile::Program),
            (DAYS_PORT, "scripts/other.dll", PortFile::Program),
        ] {
            assert_eq!(port_file(game, file), expected, "{file}");
        }
    }

    #[test]
    fn only_our_folders_have_the_mark() {
        assert_eq!(days_mod_folder("Cloud", 0x1a2b), "Cloud (Moogle 1A2B)");
        assert!(is_days_mod_folder("Cloud (Moogle 1A2B)"));
        for other in [
            "Cloud",
            " (Moogle 1A2B)",
            "Moogle",
            "Cloud (Moogle 1A2)",
            "A (Moogle 1A2B) 2",
        ] {
            assert!(!is_days_mod_folder(other), "{other}");
        }
    }
}
