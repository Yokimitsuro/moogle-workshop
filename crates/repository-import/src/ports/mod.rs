//! Mods that are loose files. They have no recipe: their folders say what they change.

mod layout;
mod place;
mod project;

use moogle_product_catalog::{MAX_MOD_INI_BYTES, MOD_INI, ModIni, PortFile, port_file};
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use crate::error::ImportError;
use crate::files::{read_repository_file, safe_virtual_path};
use crate::limits::{MAX_ASSETS, MAX_MANIFEST_BYTES};
use crate::manifest::{Asset, LegacyManifest};
pub(crate) use layout::files_for;
pub use layout::{Layout, find};
pub use place::install_path;
pub(crate) use place::place;
pub(crate) use project::GAME_FILES;

const MAX_DEPTH: usize = 32;
const HAS_LIBRARY: &str = "Este mod incluye un programa (DLL). El juego solo lo usa si activas el código nativo en su página de mods.";
const PROGRAMS_LEFT_OUT: &str = "Este mod incluye programas. No se instalan.";
const SAVED_GAME_LEFT_OUT: &str =
    "Este mod incluye un archivo de tu partida. No se instala, para no perder la tuya.";

/// Reads a mod of these games. `None` when it has a recipe, or when it is something else.
pub(crate) fn read_manifest(root: &Path) -> Result<Option<LegacyManifest>, ImportError> {
    match read_repository_file(root, "mod.yml", MAX_MANIFEST_BYTES) {
        Ok(bytes) => return project::read(root, &bytes),
        Err(ImportError::MissingSource(_)) => (),
        Err(ImportError::TooLarge) => return Err(ImportError::ManifestTooLarge),
        Err(error) => return Err(error),
    }
    let mut files = Vec::new();
    list_files(root, "", 0, &mut files)?;
    files.sort_unstable();
    let Some(layout) = find(&files)? else {
        return Ok(None);
    };
    let mut manifest = LegacyManifest {
        title: layout.name().to_owned(),
        game: Some(layout.game.to_owned()),
        ..LegacyManifest::default()
    };
    let mut notes = BTreeSet::new();
    for file in &files {
        let Some(target) = file.strip_prefix(layout.folder.as_str()) else {
            continue;
        };
        match port_file(layout.game, target) {
            PortFile::Install => {
                if target.to_ascii_lowercase().ends_with(".dll") {
                    notes.insert(HAS_LIBRARY);
                }
                let asset = Asset::copy(target.to_owned(), file.clone());
                manifest.assets.push(asset);
            }
            PortFile::Program => {
                notes.insert(PROGRAMS_LEFT_OUT);
            }
            PortFile::SavedGame => {
                notes.insert(SAVED_GAME_LEFT_OUT);
            }
            PortFile::Unused => (),
        }
        if target.eq_ignore_ascii_case(MOD_INI) {
            let bytes = read_repository_file(root, file, MAX_MOD_INI_BYTES)?;
            let about = ModIni::read(&bytes);
            manifest.title = about.name.unwrap_or(manifest.title);
            manifest.original_author = about.author;
            manifest.description = about.description;
        }
        if is_icon(target) {
            manifest.logo = Some(file.clone());
        }
    }
    manifest.notes = notes.into_iter().map(str::to_owned).collect();
    if manifest.assets.is_empty() {
        return Err(ImportError::MissingFiles);
    }
    Ok(Some(manifest))
}

fn is_icon(target: &str) -> bool {
    let name = target.to_ascii_lowercase();
    matches!(name.as_str(), "icon.png" | "icon.jpg" | "icon.webp")
}

/// Every file of a folder. The hidden ones, such as `.git`, are not part of the mod.
pub(crate) fn list_files(
    root: &Path,
    folder: &str,
    depth: usize,
    files: &mut Vec<String>,
) -> Result<(), ImportError> {
    if depth > MAX_DEPTH {
        return Err(ImportError::TooLarge);
    }
    for entry in fs::read_dir(root.join(folder))? {
        let entry = entry?;
        let name = entry
            .file_name()
            .into_string()
            .map_err(|name| ImportError::UnsafePath(name.to_string_lossy().into_owned()))?;
        if name.starts_with('.') || name == "__MACOSX" {
            continue;
        }
        let path = format!("{folder}{name}");
        safe_virtual_path(&path)?;
        let kind = entry.file_type()?;
        if kind.is_symlink() {
            return Err(ImportError::UnsupportedFile(path));
        }
        if kind.is_dir() {
            list_files(root, &format!("{path}/"), depth + 1, files)?;
        } else if files.len() == MAX_ASSETS {
            return Err(ImportError::TooLarge);
        } else {
            files.push(path);
        }
    }
    Ok(())
}
