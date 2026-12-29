use moogle_domain::{EditionId, GameId, ModId, ProfileId};
use moogle_library::MoveDirection;
use moogle_product_catalog::{game_by_id, product_by_id};
use moogle_profile_resolver::{ProfileResolver, ResolutionReport};
use std::path::PathBuf;
use tauri::Manager;

use crate::library::store::{LibraryWrite, app_library_store, package_key};
use crate::profiles::state::{ProfileState, profile_state, require_game_profile};

#[tauri::command(async)]
pub(crate) fn load_profile_state(app: tauri::AppHandle) -> Result<ProfileState, String> {
    let library = app_library_store(&app)?
        .load()
        .map_err(|error| error.to_string())?;
    Ok(profile_state(&library))
}

#[tauri::command(async)]
pub(crate) fn create_profile(
    app: tauri::AppHandle,
    game_id: String,
    name: String,
) -> Result<ProfileState, String> {
    let edition = match game_id.as_str() {
        "kh-358-2-days" | "kh-recoded" => {
            EditionId::new("khmelonmix-ds").map_err(|error| error.to_string())?
        }
        _ => {
            let game = game_by_id(&game_id).ok_or_else(|| "Unknown game".to_owned())?;
            if !crate::play::can_install_mods(&game_id) {
                return Err("Installing mods for this game is not supported yet.".to_owned());
            }
            let product =
                product_by_id(game.product_id).ok_or_else(|| "Unknown product".to_owned())?;
            EditionId::new(product.edition).map_err(|error| error.to_string())?
        }
    };
    let library_write = app.state::<LibraryWrite>();
    let _write_guard = library_write.lock().map_err(|error| error.to_string())?;
    let store = app_library_store(&app)?;
    let mut library = store.load().map_err(|error| error.to_string())?;
    library
        .create_game_profile(
            name,
            edition,
            GameId::new(&game_id).map_err(|error| error.to_string())?,
        )
        .map_err(|error| error.to_string())?;
    store.save(&library).map_err(|error| error.to_string())?;
    Ok(profile_state(&library))
}

#[tauri::command(async)]
pub(crate) fn rename_profile(
    app: tauri::AppHandle,
    profile_id: String,
    name: String,
) -> Result<ProfileState, String> {
    let id = profile_id
        .parse::<ProfileId>()
        .map_err(|error| error.to_string())?;
    let library_write = app.state::<LibraryWrite>();
    let _write_guard = library_write.lock().map_err(|error| error.to_string())?;
    let store = app_library_store(&app)?;
    let mut library = store.load().map_err(|error| error.to_string())?;
    library
        .rename_profile(id, name)
        .map_err(|error| error.to_string())?;
    store.save(&library).map_err(|error| error.to_string())?;
    Ok(profile_state(&library))
}

/// Chooses the folder of the game that a profile uses. Without one, it is the usual folder.
#[tauri::command(async)]
pub(crate) fn set_profile_installation(
    app: tauri::AppHandle,
    profile_id: String,
    root: Option<String>,
) -> Result<ProfileState, String> {
    let id = profile_id
        .parse::<ProfileId>()
        .map_err(|error| error.to_string())?;
    let library_write = app.state::<LibraryWrite>();
    let _write_guard = library_write.lock().map_err(|error| error.to_string())?;
    let store = app_library_store(&app)?;
    let mut library = store.load().map_err(|error| error.to_string())?;
    library
        .set_profile_installation(id, root.map(PathBuf::from))
        .map_err(|error| error.to_string())?;
    store.save(&library).map_err(|error| error.to_string())?;
    Ok(profile_state(&library))
}

/// Turns on or off, for a profile, a mod that the player put in the folder of the game.
#[tauri::command(async)]
pub(crate) fn set_profile_folder_mod_enabled(
    app: tauri::AppHandle,
    profile_id: String,
    folder: String,
    enabled: bool,
) -> Result<ProfileState, String> {
    let id = profile_id
        .parse::<ProfileId>()
        .map_err(|error| error.to_string())?;
    let library_write = app.state::<LibraryWrite>();
    let _write_guard = library_write.lock().map_err(|error| error.to_string())?;
    let store = app_library_store(&app)?;
    let mut library = store.load().map_err(|error| error.to_string())?;
    library
        .set_folder_mod_enabled(id, folder, enabled)
        .map_err(|error| error.to_string())?;
    store.save(&library).map_err(|error| error.to_string())?;
    Ok(profile_state(&library))
}

#[tauri::command(async)]
pub(crate) fn delete_profile(
    app: tauri::AppHandle,
    profile_id: String,
) -> Result<ProfileState, String> {
    let id = profile_id
        .parse::<ProfileId>()
        .map_err(|error| error.to_string())?;
    let library_write = app.state::<LibraryWrite>();
    let _write_guard = library_write.lock().map_err(|error| error.to_string())?;
    let store = app_library_store(&app)?;
    let mut library = store.load().map_err(|error| error.to_string())?;
    library
        .delete_profile(id)
        .map_err(|error| error.to_string())?;
    store.save(&library).map_err(|error| error.to_string())?;
    Ok(profile_state(&library))
}

#[tauri::command(async)]
pub(crate) fn activate_profile(
    app: tauri::AppHandle,
    profile_id: String,
) -> Result<ProfileState, String> {
    let profile_id = profile_id
        .parse::<ProfileId>()
        .map_err(|error| error.to_string())?;
    let library_write = app.state::<LibraryWrite>();
    let _write_guard = library_write.lock().map_err(|error| error.to_string())?;
    let store = app_library_store(&app)?;
    let mut library = store.load().map_err(|error| error.to_string())?;
    library
        .set_active_profile(profile_id)
        .map_err(|error| error.to_string())?;
    store.save(&library).map_err(|error| error.to_string())?;
    Ok(profile_state(&library))
}

#[tauri::command(async)]
pub(crate) fn assign_profile_mod(
    app: tauri::AppHandle,
    profile_id: String,
    mod_id: String,
    version: String,
    variant_id: String,
) -> Result<ProfileState, String> {
    let profile_id = profile_id
        .parse::<ProfileId>()
        .map_err(|error| error.to_string())?;
    let key = package_key(mod_id, version)?;
    let library_write = app.state::<LibraryWrite>();
    let _write_guard = library_write.lock().map_err(|error| error.to_string())?;
    let store = app_library_store(&app)?;
    let mut library = store.load().map_err(|error| error.to_string())?;
    require_game_profile(&library, profile_id)?;
    super::assign::assign_with_dependencies(&mut library, profile_id, key, &variant_id)?;
    store.save(&library).map_err(|error| error.to_string())?;
    Ok(profile_state(&library))
}

#[tauri::command(async)]
pub(crate) fn unassign_profile_mod(
    app: tauri::AppHandle,
    profile_id: String,
    mod_id: String,
) -> Result<ProfileState, String> {
    let profile_id = profile_id
        .parse::<ProfileId>()
        .map_err(|error| error.to_string())?;
    let mod_id = ModId::new(mod_id).map_err(|error| error.to_string())?;
    let library_write = app.state::<LibraryWrite>();
    let _write_guard = library_write.lock().map_err(|error| error.to_string())?;
    let store = app_library_store(&app)?;
    let mut library = store.load().map_err(|error| error.to_string())?;
    library
        .unassign_mod(profile_id, &mod_id)
        .map_err(|error| error.to_string())?;
    store.save(&library).map_err(|error| error.to_string())?;
    Ok(profile_state(&library))
}

#[tauri::command(async)]
pub(crate) fn set_profile_mod_enabled(
    app: tauri::AppHandle,
    profile_id: String,
    mod_id: String,
    enabled: bool,
) -> Result<ProfileState, String> {
    let profile_id = profile_id
        .parse::<ProfileId>()
        .map_err(|error| error.to_string())?;
    let mod_id = ModId::new(mod_id).map_err(|error| error.to_string())?;
    let library_write = app.state::<LibraryWrite>();
    let _write_guard = library_write.lock().map_err(|error| error.to_string())?;
    let store = app_library_store(&app)?;
    let mut library = store.load().map_err(|error| error.to_string())?;
    library
        .set_mod_enabled(profile_id, &mod_id, enabled)
        .map_err(|error| error.to_string())?;
    store.save(&library).map_err(|error| error.to_string())?;
    Ok(profile_state(&library))
}

#[tauri::command(async)]
pub(crate) fn set_profile_mod_option_enabled(
    app: tauri::AppHandle,
    profile_id: String,
    mod_id: String,
    option_id: String,
    enabled: bool,
) -> Result<ProfileState, String> {
    let profile_id = profile_id
        .parse::<ProfileId>()
        .map_err(|error| error.to_string())?;
    let mod_id = ModId::new(mod_id).map_err(|error| error.to_string())?;
    let library_write = app.state::<LibraryWrite>();
    let _write_guard = library_write.lock().map_err(|error| error.to_string())?;
    let store = app_library_store(&app)?;
    let mut library = store.load().map_err(|error| error.to_string())?;
    library
        .set_mod_option_enabled(profile_id, &mod_id, &option_id, enabled)
        .map_err(|error| error.to_string())?;
    store.save(&library).map_err(|error| error.to_string())?;
    Ok(profile_state(&library))
}

#[tauri::command(async)]
pub(crate) fn move_profile_mod(
    app: tauri::AppHandle,
    profile_id: String,
    mod_id: String,
    direction: String,
) -> Result<ProfileState, String> {
    let profile_id = profile_id
        .parse::<ProfileId>()
        .map_err(|error| error.to_string())?;
    let mod_id = ModId::new(mod_id).map_err(|error| error.to_string())?;
    let direction = match direction.as_str() {
        "earlier" => MoveDirection::Earlier,
        "later" => MoveDirection::Later,
        "first" => MoveDirection::First,
        "last" => MoveDirection::Last,
        _ => return Err("Dirección de prioridad desconocida".to_owned()),
    };
    let library_write = app.state::<LibraryWrite>();
    let _write_guard = library_write.lock().map_err(|error| error.to_string())?;
    let store = app_library_store(&app)?;
    let mut library = store.load().map_err(|error| error.to_string())?;
    library
        .move_mod(profile_id, &mod_id, direction)
        .map_err(|error| error.to_string())?;
    store.save(&library).map_err(|error| error.to_string())?;
    Ok(profile_state(&library))
}

#[tauri::command(async)]
pub(crate) fn resolve_profile(
    app: tauri::AppHandle,
    profile_id: String,
) -> Result<ResolutionReport, String> {
    let profile_id = profile_id
        .parse::<ProfileId>()
        .map_err(|error| error.to_string())?;
    let library = app_library_store(&app)?
        .load()
        .map_err(|error| error.to_string())?;
    require_game_profile(&library, profile_id)?;
    ProfileResolver::resolve(&library, profile_id).map_err(|error| error.to_string())
}
