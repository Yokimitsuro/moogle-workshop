//! The mods that the player put in the folder of a game, without this application.

use moogle_adapter_ports::{DaysMods, OwnMod, game_at};
use moogle_product_catalog::DAYS_PORT;
use serde::Serialize;
use std::path::Path;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct FolderMod {
    folder: String,
    name: String,
    author: Option<String>,
    description: Option<String>,
    /// How the player has it. A profile can say something else.
    enabled: bool,
}

/// Only 358/2 Days has a folder for mods. For the other games it is empty.
#[tauri::command(async)]
pub(crate) fn game_folder_mods(root: String) -> Result<Vec<FolderMod>, String> {
    let root = Path::new(&root);
    if game_at(root) != Some(DAYS_PORT) {
        return Ok(Vec::new());
    }
    let found = DaysMods::at(root).and_then(|mods| mods.own_mods());
    let found = found.map_err(|error| error.to_string())?.into_iter();
    let shown = |one: OwnMod| FolderMod {
        folder: one.folder,
        name: one.name,
        author: one.author,
        description: one.description,
        enabled: one.enabled,
    };
    Ok(found.map(shown).collect())
}
