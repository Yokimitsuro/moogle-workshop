//! Tells the player which mods of a profile change the same files.

use moogle_domain::ProfileId;
use moogle_mod_package::PackageLimits;
use serde::Serialize;

use crate::library::store::app_library_store;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ModClash {
    mod_id: String,
    winner_id: String,
    /// The files of the mod where the other one wins.
    files: usize,
    /// All the files that the mod changes.
    total: usize,
}

#[tauri::command]
pub(crate) async fn profile_clashes(
    app: tauri::AppHandle,
    profile_id: String,
) -> Result<Vec<ModClash>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let profile_id = profile_id
            .parse::<ProfileId>()
            .map_err(|error| error.to_string())?;
        let library = app_library_store(&app)?
            .load()
            .map_err(|error| error.to_string())?;
        let limits = PackageLimits::default();
        let clashes = moogle_profile_planner::profile_clashes(&library, profile_id, &limits)
            .map_err(|error| error.to_string())?;
        Ok(clashes
            .into_iter()
            .map(|clash| ModClash {
                mod_id: clash.loser.to_string(),
                winner_id: clash.winner.to_string(),
                files: clash.files,
                total: clash.total,
            })
            .collect())
    })
    .await
    .map_err(|error| error.to_string())?
}
