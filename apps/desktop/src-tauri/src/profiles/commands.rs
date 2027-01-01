//! What the interface can change in the profiles.

use moogle_domain::{EditionId, GameId, ModId, ProfileId};
use moogle_library::{ListedMod, ModLibrary, MoveDirection};
use moogle_product_catalog::{DS_EDITION, game_by_id, is_ds_game, product_by_id};
use moogle_profile_resolver::{ProfileResolver, ResolutionReport};
use serde::Deserialize;
use std::path::PathBuf;
use tauri::Manager;

use crate::library::store::{LibraryWrite, app_library_store, package_key};
use crate::profiles::assign::{assign_with_dependencies, set_options};
use crate::profiles::state::{ProfileState, profile_state, require_game_profile};

type Result<T> = std::result::Result<T, String>;

fn text(error: impl ToString) -> String {
    error.to_string()
}

fn profile(id: &str) -> Result<ProfileId> {
    id.parse().map_err(text)
}

/// Changes the library and saves it. If something fails, it stays as it was.
fn change(
    app: &tauri::AppHandle,
    edit: impl FnOnce(&mut ModLibrary) -> Result<()>,
) -> Result<ProfileState> {
    let library_write = app.state::<LibraryWrite>();
    let _guard = library_write.lock().map_err(text)?;
    let store = app_library_store(app)?;
    let mut library = store.load().map_err(text)?;
    edit(&mut library)?;
    store.save(&library).map_err(text)?;
    Ok(profile_state(&library))
}

#[tauri::command(async)]
pub(crate) fn load_profile_state(app: tauri::AppHandle) -> Result<ProfileState> {
    let library = app_library_store(&app)?.load().map_err(text)?;
    Ok(profile_state(&library))
}

#[tauri::command(async)]
pub(crate) fn create_profile(
    app: tauri::AppHandle,
    game_id: String,
    name: String,
) -> Result<ProfileState> {
    let edition = if is_ds_game(&game_id) {
        DS_EDITION
    } else {
        let game = game_by_id(&game_id).ok_or("Unknown game")?;
        if !crate::play::can_install_mods(&game_id) {
            return Err("Installing mods for this game is not supported yet.".to_owned());
        }
        let product = product_by_id(game.product_id).ok_or("Unknown product")?;
        product.edition
    };
    let edition = EditionId::new(edition).map_err(text)?;
    let game = GameId::new(&game_id).map_err(text)?;
    change(&app, |library| {
        let created = library.create_game_profile(name, edition, game);
        created.map(|_| ()).map_err(text)
    })
}

#[tauri::command(async)]
pub(crate) fn rename_profile(
    app: tauri::AppHandle,
    profile_id: String,
    name: String,
) -> Result<ProfileState> {
    let id = profile(&profile_id)?;
    change(&app, |library| {
        library.rename_profile(id, name).map_err(text)
    })
}

/// Chooses the folder of the game that a profile uses. Without one, it is the usual folder.
#[tauri::command(async)]
pub(crate) fn set_profile_installation(
    app: tauri::AppHandle,
    profile_id: String,
    root: Option<String>,
) -> Result<ProfileState> {
    let id = profile(&profile_id)?;
    let root = root.map(PathBuf::from);
    change(&app, |library| {
        library.set_profile_installation(id, root).map_err(text)
    })
}

/// Chooses whether a profile has saves for itself. The ones that it has are never deleted here.
#[tauri::command(async)]
pub(crate) fn set_profile_own_saves(
    app: tauri::AppHandle,
    profile_id: String,
    own_saves: bool,
) -> Result<ProfileState> {
    let id = profile(&profile_id)?;
    change(&app, |library| {
        library.set_own_saves(id, own_saves).map_err(text)
    })
}

/// Turns on or off, for a profile, a mod that the player put in the folder of the game.
#[tauri::command(async)]
pub(crate) fn set_profile_folder_mod_enabled(
    app: tauri::AppHandle,
    profile_id: String,
    folder: String,
    enabled: bool,
) -> Result<ProfileState> {
    let id = profile(&profile_id)?;
    change(&app, |library| {
        let changed = library.set_folder_mod_enabled(id, folder, enabled);
        changed.map_err(text)
    })
}

#[tauri::command(async)]
pub(crate) fn delete_profile(
    app: tauri::AppHandle,
    profile_id: String,
    delete_saves: bool,
) -> Result<ProfileState> {
    let id = profile(&profile_id)?;
    let state = change(&app, |library| {
        library.delete_profile(id).map_err(text)?;
        if delete_saves {
            crate::play::saves::forget(&app, id)?;
        }
        Ok(())
    })?;
    crate::khmelonmix::forget_profile(&app, id);
    Ok(state)
}

#[tauri::command(async)]
pub(crate) fn activate_profile(app: tauri::AppHandle, profile_id: String) -> Result<ProfileState> {
    let id = profile(&profile_id)?;
    change(&app, |library| library.set_active_profile(id).map_err(text))
}

#[tauri::command(async)]
pub(crate) fn assign_profile_mod(
    app: tauri::AppHandle,
    profile_id: String,
    mod_id: String,
    version: String,
    variant_id: String,
    options: Vec<String>,
) -> Result<ProfileState> {
    let id = profile(&profile_id)?;
    let key = package_key(mod_id, version)?;
    let mod_id = key.mod_id.clone();
    let options: Vec<_> = options.into_iter().map(|option| (option, true)).collect();
    change(&app, |library| {
        require_game_profile(library, id)?;
        assign_with_dependencies(library, id, key, &variant_id)?;
        set_options(library, id, &mod_id, &options)
    })
}

#[tauri::command(async)]
pub(crate) fn unassign_profile_mod(
    app: tauri::AppHandle,
    profile_id: String,
    mod_id: String,
) -> Result<ProfileState> {
    let id = profile(&profile_id)?;
    let mod_id = ModId::new(mod_id).map_err(text)?;
    change(&app, |library| {
        library.unassign_mod(id, &mod_id).map_err(text)
    })
}

#[tauri::command(async)]
pub(crate) fn set_profile_mod_enabled(
    app: tauri::AppHandle,
    profile_id: String,
    mod_id: String,
    enabled: bool,
) -> Result<ProfileState> {
    let id = profile(&profile_id)?;
    let mod_id = ModId::new(mod_id).map_err(text)?;
    change(&app, |library| {
        library.set_mod_enabled(id, &mod_id, enabled).map_err(text)
    })
}

#[tauri::command(async)]
pub(crate) fn set_profile_mod_option_enabled(
    app: tauri::AppHandle,
    profile_id: String,
    mod_id: String,
    option_id: String,
    enabled: bool,
) -> Result<ProfileState> {
    let id = profile(&profile_id)?;
    let mod_id = ModId::new(mod_id).map_err(text)?;
    change(&app, |library| {
        let changed = library.set_mod_option_enabled(id, &mod_id, &option_id, enabled);
        changed.map_err(text)
    })
}

/// The mod that the player moves in the list of a profile.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum MovedMod {
    Package(String),
    Folder(String),
}

/// `folders` are the mods of the folder of the game, in the order that the player sees.
#[tauri::command(async)]
pub(crate) fn move_profile_mod(
    app: tauri::AppHandle,
    profile_id: String,
    moved: MovedMod,
    direction: String,
    folders: Vec<String>,
) -> Result<ProfileState> {
    let id = profile(&profile_id)?;
    let moved = match moved {
        MovedMod::Package(id) => ListedMod::Package(ModId::new(id).map_err(text)?),
        MovedMod::Folder(folder) => ListedMod::Folder(folder),
    };
    let direction = match direction.as_str() {
        "earlier" => MoveDirection::Earlier,
        "later" => MoveDirection::Later,
        "first" => MoveDirection::First,
        "last" => MoveDirection::Last,
        _ => return Err("Dirección de prioridad desconocida".to_owned()),
    };
    change(&app, |library| {
        let changed = library.move_mod(id, moved, direction, &folders);
        changed.map(|_| ()).map_err(text)
    })
}

#[tauri::command(async)]
pub(crate) fn resolve_profile(
    app: tauri::AppHandle,
    profile_id: String,
) -> Result<ResolutionReport> {
    let id = profile(&profile_id)?;
    let library = app_library_store(&app)?.load().map_err(text)?;
    require_game_profile(&library, id)?;
    ProfileResolver::resolve(&library, id).map_err(text)
}
