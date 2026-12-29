//! What a folder has, before the mod is made.

use moogle_product_catalog::{MAX_MOD_INI_BYTES, MOD_INI, ModIni};
use serde::Serialize;
use std::fs;
use std::path::Path;

use crate::Progress;
use crate::error::{Error, Result};
use crate::folder;
use crate::game::{self, Game, GameFiles, Kind};
use crate::icon::{ModIcon, read_icon};
use crate::place::{Placed, place};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderReview {
    /// The name of the folder, or the one that the author wrote in its `mod.ini`.
    pub name: String,
    pub author: Option<String>,
    pub description: Option<String>,
    pub icon: Option<ModIcon>,
    /// The files of the mod, as the game knows them.
    pub files: Vec<String>,
    pub size: u64,
    /// Files that the game does not use, so they are not part of the mod.
    pub left_out: Vec<String>,
    /// Files for the same place as another one. Only the first is used.
    pub repeated: Vec<String>,
    /// Files that the installed game does not have. They can be new, or have a wrong name.
    pub unknown: Vec<String>,
    /// The mod has scripts or libraries, and the player will have to accept them.
    pub runs_code: bool,
}

/// Looks at the files of a folder. Without `installed`, nobody knows whether the game has them.
pub fn review(
    root: &Path,
    game: &str,
    installed: Option<&dyn GameFiles>,
    progress: Progress<'_>,
) -> Result<FolderReview> {
    let game = game::find(game)?;
    let placed = read(root, &game, installed, progress)?;
    Ok(describe(root, &game, &placed))
}

/// The files of the folder, and where they go.
pub(crate) fn read(
    root: &Path,
    game: &Game,
    installed: Option<&dyn GameFiles>,
    progress: Progress<'_>,
) -> Result<Placed> {
    let files = folder::list(root, progress)?;
    let placed = place(game, &files, installed)?;
    if progress("reviewing", 0, 0) {
        Ok(placed)
    } else {
        Err(Error::Cancelled)
    }
}

pub(crate) fn describe(root: &Path, game: &Game, placed: &Placed) -> FolderReview {
    let folder_name = root.file_name().unwrap_or_default().to_string_lossy();
    let about = if game.is_days() {
        read_mod_ini(root, placed)
    } else {
        ModIni::default()
    };
    let runs_code = |target: &str| match game.kind {
        Kind::Collection => {
            let target = target.to_ascii_lowercase();
            ["scripts/", "dll/", "dlls/"]
                .iter()
                .any(|folder| target.starts_with(folder))
        }
        Kind::Port => target.to_ascii_lowercase().ends_with(".dll"),
        Kind::Unreal => false,
    };
    let (icon_file, icon) = find_icon(root, placed).unzip();
    let mut left_out = placed.left_out.clone();
    left_out.retain(|file| Some(file) != icon_file.as_ref());
    FolderReview {
        name: about.name.unwrap_or_else(|| folder_name.into_owned()),
        author: about.author,
        description: about.description,
        icon,
        size: placed.files.iter().map(|file| file.size).sum(),
        runs_code: placed.files.iter().any(|file| runs_code(&file.target)),
        files: targets(placed),
        left_out,
        repeated: placed.repeated.clone(),
        unknown: placed.unknown.clone(),
    }
}

fn targets(placed: &Placed) -> Vec<String> {
    let files = placed.files.iter();
    files.map(|file| file.target.clone()).collect()
}

/// 358/2 Days has a file with the name and the author of each mod.
fn read_mod_ini(root: &Path, placed: &Placed) -> ModIni {
    let mut files = placed.files.iter();
    files
        .find(|file| file.target.eq_ignore_ascii_case(MOD_INI) && file.size <= MAX_MOD_INI_BYTES)
        .and_then(|file| fs::read(root.join(&file.source)).ok())
        .map(|bytes| ModIni::read(&bytes))
        .unwrap_or_default()
}

/// The picture next to the files, and its name in the folder.
fn find_icon(root: &Path, placed: &Placed) -> Option<(String, ModIcon)> {
    ["icon.png", "icon.jpg", "icon.jpeg", "icon.webp"]
        .iter()
        .find_map(|name| {
            let used = placed.files.iter().map(|file| &file.source);
            let mut files = placed.left_out.iter().chain(used);
            let file = files.find(|file| file.eq_ignore_ascii_case(name))?;
            Some((file.clone(), read_icon(&root.join(file)).ok()?))
        })
}
