//! The folders that the player can choose for the big files.

use moogle_product_catalog::KH_PRODUCTS;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use tempfile::NamedTempFile;

use crate::system::host::display_path;

/// What the interface shows of one of them.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ChosenFolder {
    folder: String,
    /// Not the usual folder of the application.
    chosen: bool,
    size: u64,
}

impl ChosenFolder {
    pub(crate) fn new(chosen: Option<&Path>, usual: &Path, size: u64) -> Self {
        Self {
            folder: display_path(chosen.unwrap_or(usual)),
            chosen: chosen.is_some(),
            size,
        }
    }
}

/// A folder where files can be written, and that is not part of a game.
pub(crate) fn check_folder(folder: &str) -> Result<PathBuf, String> {
    let path = PathBuf::from(folder);
    if !path.is_absolute() || folder.len() > 1024 || NamedTempFile::new_in(&path).is_err() {
        return Err("This folder cannot be used.".into());
    }
    let is_game = |folder: &Path| {
        KH_PRODUCTS.iter().any(|product| {
            moogle_installation_pc::validate_product_root(product.id, folder)
                .is_ok_and(|report| report.matched().is_some())
        })
    };
    if path.ancestors().any(is_game) {
        return Err("Choose a folder that is not inside a game.".into());
    }
    Ok(path)
}

/// A choice that cannot be read is like none.
pub(crate) fn read_choice<T: DeserializeOwned + Default>(file: &Path) -> T {
    fs::read(file)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

pub(crate) fn save_choice(file: &Path, choice: &impl Serialize) -> io::Result<()> {
    let folder = file.parent().unwrap_or(file);
    fs::create_dir_all(folder)?;
    let mut new = NamedTempFile::new_in(folder)?;
    serde_json::to_writer(&mut new, choice)?;
    new.flush()?;
    new.as_file().sync_all()?;
    new.persist(file)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_folders_that_can_be_written_are_accepted() {
        let temp = tempfile::tempdir().unwrap();
        assert!(check_folder(temp.path().to_str().unwrap()).is_ok());
        for folder in ["mods", temp.path().join("missing").to_str().unwrap()] {
            assert!(check_folder(folder).is_err(), "{folder}");
        }
    }
}
