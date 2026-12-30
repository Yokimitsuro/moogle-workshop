//! The mods of the games with loose files.

use moogle_extraction::extraction_date;
use moogle_product_catalog::{PortFile, melody_folder, port_file};
use moogle_repository_import::{ImportError, find_port_mod};

use super::{Placed, is_valid};
use crate::error::{Error, Result};
use crate::folder::FolderFile;
use crate::game::{Game, GameFiles};

pub(super) fn place(
    game: &Game,
    files: &[FolderFile],
    installed: Option<&dyn GameFiles>,
) -> Result<Placed> {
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
        // The games are for Windows, where the capital letters of their folders do not matter.
        let (folder, inside) = target.split_once('/').unwrap_or(("", target));
        let target = if game.is_coded() {
            format!("{}/{inside}", folder.to_ascii_lowercase())
        } else if game.is_melody() {
            format!("{}/{inside}", melody_folder(folder).unwrap_or(folder))
        } else {
            target.to_owned()
        };
        if file.modified == Some(extraction_date(&target)) {
            placed.unchanged += 1;
        } else {
            placed.add_known(file, target, installed);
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
