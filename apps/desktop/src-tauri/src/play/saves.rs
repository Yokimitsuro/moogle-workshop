//! The saves of a profile. They are in the game only while it is played.

use moogle_domain::ProfileId;
use moogle_library::ModProfile;
use moogle_product_catalog::{game_by_id, product_by_id};
use moogle_saved_games::{Place, SavesError, Store, Vault, can_have_own_saves};
use std::path::{Path, PathBuf};
use std::time::Duration;
use tauri::Manager as _;
use tauri_plugin_opener::OpenerExt as _;

use super::clients::require_closed_for_saves;
use super::game_exit;
use super::{Explain as _, Result};
use crate::system::host::display_path;

const FOLDER: &str = "saves";
/// Only the games of Steam have it.
const STEAM_LIBRARY: &str = "steam_api64.dll";
const NO_PLACE: &str = "We could not find where the game keeps its saves. Play once without the saves of the profile, save, and try again.";

pub(crate) fn vault(app: &tauri::AppHandle) -> Result<Vault> {
    let folder = app.path().app_data_dir().explain()?;
    Ok(Vault::new(folder.join(FOLDER)))
}

/// How long Wine can need to open a game. On Windows, it is there at once.
const START: Duration = Duration::from_secs(if cfg!(windows) { 0 } else { 90 });

/// Gives the saves of the player back after a power cut. An open game still needs the others, also
/// the one that is about to appear.
pub(super) fn repair(vault: &Vault) -> Result<()> {
    let Some(playing) = vault.playing().explain()? else {
        return Ok(());
    };
    let is_starting = vault.age().is_some_and(|age| age < START);
    if is_starting || game_exit::is_running(&playing.program) {
        return Ok(());
    }
    vault.finish(None).explain()
}

/// The same when the application opens. The helper of an open game may not be there any more.
pub(crate) fn repair_or_wait(app: &tauri::AppHandle) -> Result<()> {
    let vault = vault(app)?;
    repair(&vault)?;
    if let Some(playing) = vault.playing().explain()? {
        let session = Session {
            id: playing.session,
            vault,
        };
        game_exit::watch(None, &playing.program, Some(&session));
    }
    Ok(())
}

/// The saves of the player can only change when no game is open, and when they are in their place.
pub(crate) fn require_idle(app: &tauri::AppHandle) -> Result<()> {
    require_closed_for_saves()?;
    let vault = vault(app)?;
    repair(&vault)?;
    match vault.playing().explain()? {
        Some(_) => Err(SavesError::Playing.to_string()),
        None => Ok(()),
    }
}

/// Deletes the saves of a profile.
pub(crate) fn forget(app: &tauri::AppHandle, profile: ProfileId) -> Result<()> {
    let vault = vault(app)?;
    repair(&vault)?;
    vault.forget(profile).explain()
}

/// A game that is going to be played with the saves of a profile.
pub(super) struct OwnSaves<'a> {
    profile: &'a ModProfile,
    game: &'a str,
    program: &'a Path,
    store: Store,
}

impl<'a> OwnSaves<'a> {
    pub(super) fn of(profile: &'a ModProfile, program: &'a Path) -> Option<Self> {
        let game = profile.game.as_ref()?.as_str();
        let is_steam = program.with_file_name(STEAM_LIBRARY).is_file();
        (profile.own_saves && can_have_own_saves(game)).then_some(Self {
            profile,
            game,
            program,
            store: if is_steam { Store::Steam } else { Store::Epic },
        })
    }

    /// Whether the player has to turn off the cloud of Steam, that could mix the saves.
    pub(super) fn needs_cloud_off(&self, vault: &Vault) -> Result<bool> {
        Ok(self.store == Store::Steam && !vault.is_cloud_off(steam_app(self.game)?).explain()?)
    }

    /// `documents` are the folders where the game may save.
    pub(super) fn start(&self, vault: Vault, documents: &[PathBuf]) -> Result<Session> {
        let places = documents.iter();
        let mut places: Vec<_> = places
            .filter_map(|documents| Place::of(documents, self.game, self.store))
            .collect();
        if places.len() > 1 {
            places.retain(Place::exists);
        }
        let place = places.first().ok_or(NO_PLACE)?;
        let profile = (self.profile.id, self.profile.name.as_str());
        let id = vault.start(place, profile, self.program).explain()?;
        Ok(Session { vault, id })
    }
}

/// The saves of a profile, while they are in the game.
#[derive(Debug, Clone)]
pub(super) struct Session {
    pub(super) vault: Vault,
    pub(super) id: String,
}

impl Session {
    pub(super) fn finish(&self) -> Result<()> {
        self.vault.finish(Some(&self.id)).explain()
    }
}

fn steam_app(game: &str) -> Result<&'static str> {
    let product = game_by_id(game).and_then(|game| product_by_id(game.product_id));
    let app = product.and_then(|product| product.steam_app_id);
    app.ok_or_else(|| "Unknown game".into())
}

/// The player says that the cloud of Steam is off for the collection of this game.
#[tauri::command(async)]
pub(crate) fn note_steam_cloud_off(app: tauri::AppHandle, game_id: String) -> Result<()> {
    let steam = steam_app(&game_id)?;
    vault(&app)?.note_cloud_off(steam).explain()
}

/// Opens the window of Steam that has the switch of the cloud.
#[tauri::command(async)]
pub(crate) fn open_steam_properties(app: tauri::AppHandle, game_id: String) -> Result<()> {
    let address = format!("steam://gameproperties/{}", steam_app(&game_id)?);
    app.opener().open_url(address, None::<&str>).explain()
}

#[tauri::command(async)]
pub(crate) fn open_saves_folder(app: tauri::AppHandle) -> Result<()> {
    let vault = vault(&app)?;
    std::fs::create_dir_all(vault.folder()).explain()?;
    let folder = display_path(vault.folder());
    app.opener().open_path(folder, None::<&str>).explain()
}

#[cfg(test)]
mod tests {
    use super::*;
    use moogle_domain::{EditionId, GameId};
    use moogle_library::ModLibrary;
    use std::fs;

    const KH2: &str = "kh2-final-mix";
    const SAVE: &str = "Epic Games Store/abc/KHIIFM.png";

    fn profile(game: &str, own_saves: bool) -> ModProfile {
        let mut library = ModLibrary::default();
        let edition = EditionId::new("pc-hd-1.5-2.5").unwrap();
        let game = GameId::new(game).unwrap();
        let id = library.create_game_profile("Seed", edition, game).unwrap();
        library.set_own_saves(id, own_saves).unwrap();
        library.profiles.remove(0)
    }

    #[test]
    fn only_some_profiles_have_their_own_saves() {
        let game = Path::new("game.exe");
        assert!(OwnSaves::of(&profile(KH2, true), game).is_some());
        assert!(OwnSaves::of(&profile(KH2, false), game).is_none());
        assert!(OwnSaves::of(&profile("kh-coded", true), game).is_none());
    }

    #[test]
    fn the_cloud_matters_only_in_the_games_of_steam() {
        let temp = tempfile::tempdir().unwrap();
        let vault = Vault::new(temp.path().join("vault"));
        let program = temp.path().join("game.exe");
        let profile = profile(KH2, true);
        let needs_cloud_off = || {
            let saves = OwnSaves::of(&profile, &program).unwrap();
            saves.needs_cloud_off(&vault).unwrap()
        };
        assert!(!needs_cloud_off());
        fs::write(temp.path().join(STEAM_LIBRARY), "").unwrap();
        assert!(needs_cloud_off());
        vault.note_cloud_off(steam_app(KH2).unwrap()).unwrap();
        assert!(!needs_cloud_off());
    }

    #[test]
    fn the_saves_come_back_when_no_game_is_open() {
        let temp = tempfile::tempdir().unwrap();
        let collection = |person: &str| {
            let documents = temp.path().join(person);
            fs::create_dir_all(&documents).unwrap();
            (
                documents.clone(),
                documents.join("KINGDOM HEARTS HD 1.5+2.5 ReMIX"),
            )
        };
        // Only one person has saved there.
        let (other, _) = collection("other");
        let (player, saves) = collection("player");
        let save = saves.join(SAVE);
        let profile = profile(KH2, true);
        let program = temp.path().join("a game that is not open.exe");
        let own_saves = OwnSaves::of(&profile, &program).unwrap();
        let vault = Vault::new(temp.path().join("vault"));
        let start = || own_saves.start(vault.clone(), &[other.clone(), player.clone()]);
        assert_eq!(start().unwrap_err(), NO_PLACE);

        fs::create_dir_all(save.parent().unwrap()).unwrap();
        fs::write(&save, "mine").unwrap();
        let session = start().unwrap();
        assert!(!save.exists());
        fs::write(&save, "seed").unwrap();
        if !START.is_zero() {
            repair(&vault).unwrap();
            assert_eq!(fs::read_to_string(&save).unwrap(), "seed");
            let notes = vault.folder().join("playing.json");
            let notes = fs::File::options().write(true).open(notes).unwrap();
            let earlier = std::time::SystemTime::now() - START;
            notes.set_modified(earlier).unwrap();
        }
        repair(&vault).unwrap();
        assert_eq!(fs::read_to_string(&save).unwrap(), "mine");
        session.finish().unwrap();
        assert_eq!(fs::read_to_string(&save).unwrap(), "mine");

        // The program of this test is open, so its saves stay.
        let open = std::env::current_exe().unwrap();
        let own_saves = OwnSaves::of(&profile, &open).unwrap();
        let session = own_saves.start(vault.clone(), &[player]).unwrap();
        repair(&vault).unwrap();
        assert_eq!(fs::read_to_string(&save).unwrap(), "seed");
        session.finish().unwrap();
        assert_eq!(fs::read_to_string(&save).unwrap(), "mine");
    }
}
