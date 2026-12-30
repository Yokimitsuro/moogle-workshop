//! The mods of Kingdom Hearts DS Project Editor (`.days` and `.recoded`). They replace files of a
//! DS game. The PC port of 358/2 Days also reads its own, from the `files` folder of a mod.

use moogle_product_catalog::{DAYS_PORT, RECODED_DS, clean_text, decode_text};
use serde::Deserialize;
use std::path::Path;

use crate::error::ImportError;
use crate::files::{hash_file, name_on_disk, repository_path, safe_virtual_path};
use crate::limits::MAX_ASSETS;
use crate::manifest::{Asset, LegacyManifest, check_yaml};

/// The codes of the games. The last letter, which is not here, is the region.
const DAYS_CODE: &str = "YKG";
const RECODED_CODE: &str = "BK9";
/// Where the port reads the files of the DS game that a mod replaces.
pub(crate) const GAME_FILES: &str = "files/";
const OTHER_REGION: &str =
    "Este mod se hizo con otra versión del juego. Puede que algo no funcione.";
const PARTS_LEFT_OUT: &str =
    "Este mod también cambia el programa del juego. Esos cambios no se incluyen.";

#[derive(Deserialize)]
struct Project {
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    author: Option<String>,
    #[serde(default)]
    description: Option<String>,
    #[serde(default, rename = "gameName")]
    game_name: Option<String>,
    #[serde(default)]
    icon: Option<String>,
    assets: Vec<ProjectFile>,
}

#[derive(Deserialize)]
struct ProjectFile {
    path: String,
    /// The digest of the file in the mod.
    #[serde(default)]
    hash: Option<String>,
}

/// `None` when this `mod.yml` is a normal recipe.
pub(super) fn read(root: &Path, bytes: &[u8]) -> Result<Option<LegacyManifest>, ImportError> {
    let text = decode_text(bytes);
    let Some(code) = game_code(&text) else {
        return Ok(None);
    };
    check_yaml(text.as_bytes())?;
    let project: Project =
        serde_yaml_ng::from_str(&text).map_err(|error| ImportError::Manifest(error.to_string()))?;
    let is_days = code.starts_with(DAYS_CODE);
    if !is_days && !code.starts_with(RECODED_CODE) {
        let name = project
            .game_name
            .as_deref()
            .and_then(|name| clean_text(name, 64));
        return Err(ImportError::OtherDsGame(name.unwrap_or(code)));
    }
    if project.assets.len() > MAX_ASSETS {
        return Err(ImportError::TooLarge);
    }
    let mut manifest = LegacyManifest {
        title: project
            .title
            .and_then(|text| clean_text(&text, 64))
            .unwrap_or_default(),
        original_author: project.author.and_then(|text| clean_text(&text, 256)),
        description: project.description.and_then(|text| clean_text(&text, 4096)),
        logo: project.icon.filter(|icon| safe_virtual_path(icon).is_ok()),
        game: Some(if is_days { DAYS_PORT } else { RECODED_DS }.to_owned()),
        is_also_for_ds: is_days,
        ..LegacyManifest::default()
    };
    // The files of Re:coded are the same in Europe and in America.
    if is_days && !code.ends_with('P') {
        manifest.notes.push(OTHER_REGION.to_owned());
    }
    for file in &project.assets {
        let path = file.path.replace('\\', "/");
        safe_virtual_path(&path)?;
        // The rest is the program of the game. The mods do not change it here.
        let Some(inside) = path.strip_prefix("root/") else {
            if manifest
                .notes
                .last()
                .is_none_or(|note| note != PARTS_LEFT_OUT)
            {
                manifest.notes.push(PARTS_LEFT_OUT.to_owned());
            }
            continue;
        };
        let source = name_on_disk(root, &path).unwrap_or_else(|| path.clone());
        let on_disk = repository_path(root, &source);
        if !on_disk.is_file() {
            return Err(ImportError::MissingSource(path));
        }
        if let Some(expected) = &file.hash
            && !hash_file(&on_disk, &path)?.eq_ignore_ascii_case(expected.trim())
        {
            return Err(ImportError::Damaged(path));
        }
        let target = if is_days {
            format!("{GAME_FILES}{inside}")
        } else {
            inside.to_owned()
        };
        manifest.assets.push(Asset::copy(target, source));
    }
    if manifest.assets.is_empty() {
        return Err(ImportError::MissingFiles);
    }
    Ok(Some(manifest))
}

/// The code of a DS game, such as `YKGP`. A normal recipe has the name of a PC game.
fn game_code(text: &str) -> Option<String> {
    let code = text.lines().find_map(|line| line.strip_prefix("game:"))?;
    let code = code.trim().trim_matches(['"', '\'']);
    let is_code = code.len() == 4
        && code
            .bytes()
            .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit())
        && text.contains("path:");
    is_code.then(|| code.to_owned())
}
