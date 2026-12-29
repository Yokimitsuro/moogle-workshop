//! The mods that have been added.

pub(crate) mod mods_folder;
pub(crate) mod new_versions;
pub(crate) mod origin;
pub(crate) mod package_copies;
pub(crate) mod presentation;
pub(crate) mod storage;
pub(crate) mod store;
pub(crate) mod summary;

use moogle_domain::ModId;
use moogle_library::{ModLibrary, PackageKey};
use semver::Version;
use serde::Serialize;
use tauri::Manager;

use crate::library::store::{LibraryWrite, app_library_store};
use crate::library::summary::{ModSummary, mod_summary_from_record};
use crate::profiles::state::{ProfileState, profile_state};

#[tauri::command(async)]
pub(crate) fn load_mod_library(app: tauri::AppHandle) -> Result<Vec<ModSummary>, String> {
    let library = app_library_store(&app)?
        .load()
        .map_err(|error| error.to_string())?;
    Ok(library
        .packages
        .iter()
        .map(mod_summary_from_record)
        .collect())
}

/// What the interface shows of the library.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct LibraryState {
    mods: Vec<ModSummary>,
    profiles: ProfileState,
}

impl LibraryState {
    pub(crate) fn new(library: &ModLibrary) -> Self {
        Self {
            mods: library
                .packages
                .iter()
                .map(mod_summary_from_record)
                .collect(),
            profiles: profile_state(library),
        }
    }
}

#[tauri::command(async)]
pub(crate) fn remove_mod_package(
    app: tauri::AppHandle,
    mod_id: String,
    version: String,
    confirmed_profile_ids: Vec<String>,
) -> Result<LibraryState, String> {
    let key = PackageKey {
        mod_id: ModId::new(mod_id).map_err(|error| error.to_string())?,
        version: Version::parse(&version).map_err(|error| error.to_string())?,
    };
    let library_write = app.state::<LibraryWrite>();
    let _write_guard = library_write.lock().map_err(|error| error.to_string())?;
    let store = app_library_store(&app)?;
    let mut library = store.load().map_err(|error| error.to_string())?;
    let mut affected: Vec<String> = library
        .profiles
        .iter()
        .filter(|profile| {
            profile
                .mods
                .iter()
                .any(|selection| selection.package == key)
        })
        .map(|profile| profile.id.to_string())
        .collect();
    let mut confirmed = confirmed_profile_ids;
    affected.sort();
    confirmed.sort();
    if affected != confirmed {
        return Err(
            "Los perfiles vinculados han cambiado. Revisa el aviso y confirma de nuevo.".into(),
        );
    }
    let removed = library
        .remove_package_with_selections(&key)
        .map_err(|error| error.to_string())?;
    store.save(&library).map_err(|error| error.to_string())?;
    // Only the library's own copy goes; the archive the user picked and the installed
    // game files are never deleted. The mod is already removed if this fails.
    if let Ok(storage) = storage::Storage::read(&app) {
        package_copies::remove_unused(&storage.packages(), &library, &[removed.path]);
    }
    Ok(LibraryState::new(&library))
}
