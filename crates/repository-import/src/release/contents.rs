//! The changes of a mod that has no list of them: its files say where they go.

use moogle_adapter_unreal_pak::{edition_for_game, movie_path};
use moogle_product_catalog::has_loose_files;
use std::collections::BTreeMap;
use std::path::Path;

use super::fetched::FetchedFile;
use crate::error::ImportError;
use crate::files::is_pak;
use crate::manifest::Asset;
use crate::ports;

pub(super) fn assets(
    root: &Path,
    game: &str,
    files: &[FetchedFile],
) -> Result<Vec<Asset>, ImportError> {
    let mut assets = BTreeMap::new();
    for file in files {
        let mut paths = Vec::new();
        ports::list_files(root, &file.folder, 0, &mut paths)?;
        let inside = paths.iter().map(|path| &path[file.folder.len()..]);
        let placed = place(game, &inside.collect::<Vec<_>>())?;
        if placed.is_empty() {
            return Err(ImportError::NothingForThisGame(file.name.clone()));
        }
        for (target, inside) in placed {
            // If two downloads have the same file, the last one is used.
            let key = (file.option.clone(), target.to_ascii_lowercase());
            let source = format!("{}{inside}", file.folder);
            let asset = Asset {
                part: file.option.clone(),
                ..Asset::copy(target, source)
            };
            assets.insert(key, asset);
        }
    }
    Ok(assets.into_values().collect())
}

/// The place of each file in the game. The ones that it does not read are left out.
pub(super) fn place(game: &str, files: &[&str]) -> Result<Vec<(String, String)>, ImportError> {
    if has_loose_files(game) {
        return ports::files_for(game, files);
    }
    if edition_for_game(game).is_none() {
        return Err(ImportError::DownloadNeedsAssets);
    }
    let target = |file: &str| {
        if is_pak(file) {
            Some(file.to_owned())
        } else {
            movie_path(game, file)
        }
    };
    let placed = files
        .iter()
        .filter_map(|file| Some((target(file)?, (*file).to_owned())));
    Ok(placed.collect())
}
