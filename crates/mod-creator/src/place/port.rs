//! The mods of the PC ports of 358/2 Days and coded.

use moogle_product_catalog::{PortFile, port_file};
use moogle_repository_import::{ImportError, find_port_mod};

use super::{Placed, is_valid};
use crate::error::{Error, Result};
use crate::folder::FolderFile;
use crate::game::Game;

pub(super) fn place(game: &Game, files: &[FolderFile]) -> Result<Placed> {
    let folder = folder_of_the_mod(game, files)?;
    let mut placed = Placed::default();
    for file in files {
        let target = file.path.strip_prefix(folder.as_str());
        let Some(target) = target.filter(|target| {
            is_valid(target, file.size) && port_file(game.id, target) == PortFile::Install
        }) else {
            placed.leave_out(file);
            continue;
        };
        if game.is_coded() {
            // The game is in Windows, and there the capital letters of its folders do not matter.
            let (folder, inside) = target.split_once('/').unwrap_or(("", target));
            let target = format!("{}/{inside}", folder.to_ascii_lowercase());
            placed.add(file, target);
        } else {
            placed.add(file, target.to_owned());
        }
    }
    Ok(placed)
}

/// It ends with a slash, and it is empty when the mod is not inside any other folder.
fn folder_of_the_mod(game: &Game, files: &[FolderFile]) -> Result<String> {
    let paths = files.iter().map(|file| &file.path).collect::<Vec<_>>();
    match find_port_mod(&paths) {
        Ok(Some(found)) if found.game == game.id => Ok(found.folder),
        Ok(_) => Ok(String::new()),
        Err(ImportError::SeveralMods) => Err(Error::SeveralMods),
        Err(error) => Err(error.into()),
    }
}
