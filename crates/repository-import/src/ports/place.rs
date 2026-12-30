//! Says where each file of a mod goes in the folder of its game.

use moogle_product_catalog::{
    DAYS_MODS, DAYS_PORT, MELODY, MELODY_FILES, PortFile, days_mod_folder, has_loose_files,
    melody_folder, port_file,
};
use sha2::{Digest, Sha256};

use crate::error::ImportError;
use crate::manifest::{NativeAction, NativeAsset};

const MAX_NAME: usize = 40;

/// Changes the targets to paths from the folder of the game. Other games stay as they are.
///
/// `id` is the identifier of the mod, so two mods never share a folder.
pub(crate) fn place(
    game: &str,
    title: &str,
    id: &str,
    assets: &mut [NativeAsset],
) -> Result<(), ImportError> {
    if !has_loose_files(game) {
        return Ok(());
    }
    for asset in assets {
        let is_file = matches!(asset.action, NativeAction::Copy(_)) && asset.package.is_none();
        if !is_file {
            return Err(ImportError::NotForThisGame(asset.target.clone()));
        }
        asset.target = install_path(game, title, id, &asset.target)?;
    }
    Ok(())
}

/// Where the game reads a file of a mod. `file` is its path inside the mod.
pub fn install_path(game: &str, title: &str, id: &str, file: &str) -> Result<String, ImportError> {
    if port_file(game, file) != PortFile::Install {
        return Err(ImportError::NotForThisGame(file.to_owned()));
    }
    // The installer only accepts these letters, which are safe in every system.
    if !file.is_ascii() || file.contains(['<', '>', '"', '|', '?', '*']) {
        return Err(ImportError::UnsafePath(file.to_owned()));
    }
    let (first, rest) = file.split_once('/').unwrap_or(("", file));
    Ok(match game {
        DAYS_PORT => format!("{DAYS_MODS}/{}/{file}", mod_folder(title, id)),
        MELODY => {
            let folder = melody_folder(first).unwrap_or(first);
            format!("{MELODY_FILES}/{folder}/{rest}")
        }
        _ => format!("{}/{rest}", first.to_ascii_lowercase()),
    })
}

/// The folder of a mod of 358/2 Days. The game shows this name, and the end says that it is ours.
fn mod_folder(title: &str, id: &str) -> String {
    let mut name = String::new();
    for letter in title.chars().map(plain) {
        let is_allowed = letter.is_ascii_alphanumeric() || " -_&'+!,".contains(letter);
        let letter = if is_allowed { letter } else { ' ' };
        let is_extra_space = letter == ' ' && (name.is_empty() || name.ends_with(' '));
        if name.len() < MAX_NAME && !is_extra_space {
            name.push(letter);
        }
    }
    let name = match name.trim_end() {
        "" => "Mod",
        name => name,
    };
    let digest = Sha256::digest(id.as_bytes());
    days_mod_folder(name, u16::from_be_bytes([digest[0], digest[1]]))
}

/// The letter without its accent.
fn plain(letter: char) -> char {
    match letter {
        'á' | 'à' | 'â' | 'ä' | 'ã' | 'å' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ò' | 'ô' | 'ö' | 'õ' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'Á' | 'À' | 'Â' | 'Ä' => 'A',
        'É' | 'È' | 'Ê' | 'Ë' => 'E',
        'Í' | 'Ì' | 'Î' | 'Ï' => 'I',
        'Ó' | 'Ò' | 'Ô' | 'Ö' => 'O',
        'Ú' | 'Ù' | 'Û' | 'Ü' => 'U',
        'ñ' => 'n',
        'Ñ' => 'N',
        'ç' => 'c',
        'Ç' => 'C',
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use moogle_product_catalog::CODED_PORT;

    #[test]
    fn each_game_has_its_folders() {
        let place = |game, file| install_path(game, "Aqua", "external.one", file).unwrap();
        assert_eq!(place(CODED_PORT, "SD/A1.TXT"), "sd/A1.TXT");
        assert_eq!(
            place(MELODY, "assetbundles/scenes/title"),
            format!("{MELODY_FILES}/AssetBundles/scenes/title")
        );
        assert!(place(DAYS_PORT, "mod.ini").starts_with("mods/Aqua (Moogle "));
        assert!(install_path(MELODY, "Aqua", "external.one", "readme.txt").is_err());
    }

    #[test]
    fn a_folder_has_the_name_of_the_mod_and_our_mark() {
        let folder = mod_folder("Días: Xión / Kité", "external.one");
        assert!(folder.starts_with("Dias Xion Kite (Moogle "), "{folder}");
        assert_eq!(folder, mod_folder("Días: Xión / Kité", "external.one"));
        assert_ne!(folder, mod_folder("Días: Xión / Kité", "external.two"));
        assert!(mod_folder("ロクサス", "a").starts_with("Mod (Moogle "));
        assert!(mod_folder(&"long ".repeat(40), "a").len() <= MAX_NAME + 14);
        // The game ignores the folders that begin with a dot.
        assert!(mod_folder("..hidden", "a").starts_with("hidden ("));
    }
}
