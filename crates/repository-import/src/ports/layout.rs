//! Finds the folder of a mod, and the game that uses those folders.

use moogle_product_catalog::{CODED_FOLDERS, CODED_PORT, DAYS_PORT, MELODY, PortFile, port_file};
use std::collections::{BTreeMap, BTreeSet};

use crate::error::ImportError;

/// A download can keep the mod in some folders, such as `Name/mods/Name`.
const MAX_WRAPPERS: usize = 3;
/// The folders that a mod of 358/2 Days can have.
const DAYS_FOLDERS: [&str; 21] = [
    "animations",
    "characters",
    "data",
    "days-mods",
    "files",
    "fonts",
    "graphics",
    "kh2",
    "kh2fx",
    "layouts",
    "menu_sounds",
    "missions",
    "models",
    "movies",
    "native",
    "rooms",
    "scripts",
    "sounds",
    "studio",
    "text",
    "textures",
];
/// Mods of other games also have these, so they prove nothing.
const COMMON_FOLDERS: [&str; 5] = ["data", "files", "native", "scripts", "text"];
/// The folders of the game itself, which a mod has inside `files`.
const DAYS_GAME_FOLDERS: [&str; 16] = [
    "ba", "db", "ev", "gameover", "mi", "mo", "mrslt", "ms", "mv", "op", "pause", "snd", "text",
    "ttl", "ui", "_unnamed",
];

/// Where a mod is among some files, and which game it is for.
#[derive(Debug, PartialEq, Eq)]
pub struct Layout {
    pub game: &'static str,
    /// It ends with a slash. Empty when the mod is not inside any folder.
    pub folder: String,
}

impl Layout {
    /// The name of the folder of the mod.
    pub(super) fn name(&self) -> &str {
        let folder = self.folder.trim_end_matches('/');
        folder.rsplit('/').next().unwrap_or_default()
    }
}

/// `None` when the files are not a mod of these games.
pub fn find(files: &[impl AsRef<str>]) -> Result<Option<Layout>, ImportError> {
    for level in 0..=MAX_WRAPPERS {
        let mut folders = BTreeMap::<&str, Vec<&str>>::new();
        for file in files {
            if let Some((folder, inside)) = split(file.as_ref(), level) {
                folders.entry(folder).or_default().push(inside);
            }
        }
        let mut found = folders.into_iter().filter_map(|(folder, files)| {
            Some(Layout {
                game: game_of(&files)?,
                folder: folder.to_owned(),
            })
        });
        match (found.next(), found.next()) {
            (Some(layout), None) => return Ok(Some(layout)),
            (Some(_), Some(_)) => return Err(ImportError::SeveralMods),
            _ => (),
        }
    }
    Ok(None)
}

/// The files that a game reads, each one with its path inside the mod. The game is known, so a mod
/// with only one folder is also found.
pub(crate) fn files_for(game: &str, files: &[&str]) -> Result<Vec<(String, String)>, ImportError> {
    let folder = match find(files)? {
        Some(layout) if layout.game == game => layout.folder,
        // A mod of 358/2 Days can have any folder, so these are all its files.
        _ if game == DAYS_PORT => String::new(),
        _ => folder_with_files(game, files)?.unwrap_or_default(),
    };
    let inside = files.iter().filter_map(|file| {
        let inside = file.strip_prefix(folder.as_str())?;
        let is_used = port_file(game, inside) == PortFile::Install;
        is_used.then(|| (inside.to_owned(), (*file).to_owned()))
    });
    Ok(inside.collect())
}

/// The first folder that has something for the game.
fn folder_with_files(game: &str, files: &[&str]) -> Result<Option<String>, ImportError> {
    for level in 0..=MAX_WRAPPERS {
        let used = files.iter().filter_map(|file| {
            let (folder, inside) = split(file, level)?;
            (port_file(game, inside) == PortFile::Install).then_some(folder)
        });
        let folders = used.collect::<BTreeSet<_>>();
        match folders.len() {
            0 => (),
            1 => return Ok(folders.first().map(|folder| (*folder).to_owned())),
            _ => return Err(ImportError::SeveralMods),
        }
    }
    Ok(None)
}

/// Separates the first `level` folders of a path.
fn split(file: &str, level: usize) -> Option<(&str, &str)> {
    if level == 0 {
        return Some(("", file));
    }
    let (slash, _) = file.match_indices('/').nth(level - 1)?;
    Some(file.split_at(slash + 1))
}

fn game_of(files: &[&str]) -> Option<&'static str> {
    if files
        .iter()
        .any(|file| file.eq_ignore_ascii_case("mod.ini"))
    {
        return Some(DAYS_PORT);
    }
    let folders = files
        .iter()
        .filter_map(|file| Some(file.split_once('/')?.0.to_ascii_lowercase()))
        .collect::<BTreeSet<_>>();
    let has = |name: &str| folders.contains(name);
    let only = |known: &[&str]| folders.iter().all(|name| known.contains(&name.as_str()));
    if has("hd") || has("sd") || (has("lang") && only(&CODED_FOLDERS)) {
        return Some(CODED_PORT);
    }
    if has("assetbundles") || has("sead") {
        return Some(MELODY);
    }
    let is_clear = folders
        .iter()
        .any(|name| !COMMON_FOLDERS.contains(&name.as_str()));
    let has_game_files = files.iter().any(|file| {
        let file = file.to_ascii_lowercase();
        let inside = file
            .strip_prefix("files/")
            .and_then(|file| file.split_once('/'));
        inside.is_some_and(|(folder, _)| DAYS_GAME_FOLDERS.contains(&folder))
    });
    (!folders.is_empty() && only(&DAYS_FOLDERS) && (is_clear || has_game_files))
        .then_some(DAYS_PORT)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(files: &[&str]) -> Option<(&'static str, String)> {
        let layout = find(files).unwrap()?;
        Some((layout.game, layout.folder))
    }

    #[test]
    fn finds_the_mod_inside_its_folders() {
        let days = |folder: &str| Some((DAYS_PORT, folder.to_owned()));
        assert_eq!(found(&["mod.ini", "scripts/main.lua"]), days(""));
        assert_eq!(found(&["Cloud/mod.ini", "Cloud/a/b.bin"]), days("Cloud/"));
        assert_eq!(
            found(&["mods/Cloud/characters/cloud/a.ini", "README.md"]),
            days("mods/Cloud/")
        );
        assert_eq!(found(&["files/UI/cm/cm.p2"]), days(""));
        let coded = Some((CODED_PORT, "Ventus/".to_owned()));
        assert_eq!(
            found(&["Ventus/sd/A0000001.TXT", "Ventus/leeme.txt"]),
            coded
        );
        for folder in [
            "",
            "Aqua/",
            "KINGDOM HEARTS Melody of Memory_Data/StreamingAssets/",
        ] {
            let melody = Some((MELODY, folder.to_owned()));
            assert_eq!(
                found(&[&format!("{folder}AssetBundles/scenes/title")]),
                melody
            );
            assert_eq!(found(&[&format!("{folder}Sead/bgm/song.bytes")]), melody);
        }
    }

    #[test]
    fn other_mods_are_not_mistaken_for_these() {
        for files in [
            &["scripts/kh2.lua"][..],
            &["files/other.bin", "data/a.bin"],
            &["src/main.rs", "data/a.bin", "graphics/a.png"],
            &["lang/es.json", "src/main.js"],
            &["Mod-WindowsNoEditor_P.pak"],
            &["readme.txt"],
        ] {
            assert_eq!(found(files), None, "{files:?}");
        }
    }

    #[test]
    fn a_known_game_needs_fewer_folders() {
        let inside = |game, files: &[&str]| {
            let found = files_for(game, files).unwrap();
            found
                .into_iter()
                .map(|(inside, _)| inside)
                .collect::<Vec<_>>()
        };
        // The `Data` folder alone could be of any game.
        for folder in ["", "Songs/", "KINGDOM HEARTS/StreamingAssets/"] {
            let files = [format!("{folder}Data/a.bin"), "readme.txt".into()];
            let files: Vec<_> = files.iter().map(String::as_str).collect();
            assert_eq!(inside(MELODY, &files), ["Data/a.bin"], "{folder}");
            assert_eq!(inside(CODED_PORT, &files), ["Data/a.bin"], "{folder}");
        }
        assert_eq!(
            inside(DAYS_PORT, &["Cloud/mod.ini", "Cloud/data/a.bin"]),
            ["mod.ini", "data/a.bin"]
        );
        assert_eq!(inside(DAYS_PORT, &["data/a.bin"]), ["data/a.bin"]);
        assert!(inside(MELODY, &["readme.txt", "setup.exe"]).is_empty());
        let several = ["One/Data/a.bin", "Two/Data/a.bin"];
        assert!(matches!(
            files_for(MELODY, &several),
            Err(ImportError::SeveralMods)
        ));
    }

    #[test]
    fn two_mods_together_are_refused() {
        let files = ["mods/Cloud/mod.ini", "mods/Sephiroth/mod.ini"];
        assert!(matches!(find(&files), Err(ImportError::SeveralMods)));
    }
}
