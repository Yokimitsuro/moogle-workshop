//! The approved mods in Settings.

use serde::Serialize;
use std::collections::BTreeMap;
use tauri::Manager;

use super::store::{Approval, Mods, store};

/// What Settings shows: names instead of files.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct ApprovedMods {
    pub(super) mods: Vec<String>,
    /// Only a loader was approved, for a profile without external code.
    #[serde(rename = "loaderOnly")]
    pub(super) loader_only: bool,
}

pub(super) fn approved_names(known: BTreeMap<Approval, Mods>) -> ApprovedMods {
    let loader_only = !known.is_empty();
    let mods = known.into_values().flatten().collect::<Mods>();
    let mut mods = mods.into_values().collect::<Vec<_>>();
    mods.sort_by_cached_key(|name| name.to_lowercase());
    ApprovedMods {
        loader_only: loader_only && mods.is_empty(),
        mods,
    }
}

#[tauri::command(async)]
pub fn approved_mods(app: tauri::AppHandle) -> Result<ApprovedMods, String> {
    Ok(approved_names(store(&app)?.load()))
}

#[tauri::command(async)]
pub fn forget_approved_code(app: tauri::AppHandle) -> Result<(), String> {
    // Play holds this lock until it has stored its own approval.
    let library_write = app.state::<crate::library::store::LibraryWrite>();
    let _guard = library_write.lock().map_err(|error| error.to_string())?;
    store(&app)?.forget().map_err(|error| error.to_string())
}
