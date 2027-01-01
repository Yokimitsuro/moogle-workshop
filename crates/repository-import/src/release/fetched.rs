//! The files of a release that are already in the folder of the repository.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

use super::contents;
use crate::error::ImportError;
use crate::files::{name_on_disk, repository_path};
use crate::games::known_game;
use crate::manifest::{Asset, LegacyManifest, Source};

/// Only this application writes this folder.
pub(super) const FOLDER: &str = ".moogle-release";
const INDEX: &str = "index.json";

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct Fetched {
    /// The part of the version of the mod that says which files these are.
    pub mark: String,
    pub(super) files: Vec<FetchedFile>,
}

/// A file of the release, or everything that was inside its ZIP.
#[derive(Debug, Serialize, Deserialize)]
pub(super) struct FetchedFile {
    pub name: String,
    /// Its path in the repository. It ends with a slash.
    pub folder: String,
    pub option: Option<String>,
}

/// Forgets the files. A new repository cannot bring this folder.
pub(crate) fn clear(root: &Path) -> Result<(), ImportError> {
    let folder = root.join(FOLDER);
    match fs::symlink_metadata(&folder) {
        Ok(found) if found.is_dir() => fs::remove_dir_all(folder)?,
        Ok(_) => fs::remove_file(folder)?,
        Err(_) => (),
    }
    Ok(())
}

impl Fetched {
    /// `None` when they have not been downloaded.
    pub fn read(root: &Path) -> Result<Option<Self>, ImportError> {
        let Ok(index) = fs::read(root.join(FOLDER).join(INDEX)) else {
            return Ok(None);
        };
        let fetched = serde_json::from_slice(&index);
        fetched
            .map(Some)
            .map_err(|error| ImportError::Io(error.into()))
    }

    pub(super) fn save(&self, root: &Path) -> Result<(), ImportError> {
        let index = serde_json::to_vec(self).map_err(|error| ImportError::Io(error.into()))?;
        fs::write(root.join(FOLDER).join(INDEX), index)?;
        Ok(())
    }

    /// Finds the files that the changes name. Without a list of changes, all of them are used.
    pub fn complete(&self, root: &Path, manifest: &mut LegacyManifest) -> Result<(), ImportError> {
        let game = manifest.game.as_deref().and_then(known_game);
        if manifest.assets.is_empty() {
            let game = game.ok_or(ImportError::DownloadNeedsGame)?;
            manifest.assets = contents::assets(root, game, &self.files)?;
        } else {
            for asset in &mut manifest.assets {
                self.locate(root, asset);
            }
            if let Some(game) = game {
                contents::add_videos(root, game, &self.files, &mut manifest.assets)?;
            }
            leave_out(root, &mut manifest.assets);
        }
        Ok(())
    }

    fn locate(&self, root: &Path, asset: &mut Asset) {
        let mut option = None;
        for source in &mut asset.source {
            self.locate_source(root, source, &mut option);
        }
        asset.part = option;
    }

    fn locate_source(&self, root: &Path, source: &mut Source, option: &mut Option<String>) {
        for child in &mut source.source {
            self.locate_source(root, child, option);
        }
        if !source.source.is_empty() || repository_path(root, &source.name).exists() {
            return;
        }
        for file in &self.files {
            let name = format!("{}{}", file.folder, source.name);
            let name = name_on_disk(root, &name).unwrap_or(name);
            if repository_path(root, &name).is_file() {
                source.name = name;
                option.clone_from(&file.option);
                return;
            }
        }
    }
}

/// A copy without its file must not take the place of another change to the same file. If nothing
/// else is left, they stay, and the importer says what is missing.
fn leave_out(root: &Path, assets: &mut [Asset]) {
    let is_missing = |asset: &Asset| {
        let source = asset.source.first().filter(|_| asset.method == "copy");
        source.is_some_and(|source| {
            !source.has_type("internal") && !repository_path(root, &source.name).exists()
        })
    };
    if assets.iter().all(is_missing) {
        return;
    }
    for asset in assets {
        asset.is_left_out = is_missing(asset);
    }
}
