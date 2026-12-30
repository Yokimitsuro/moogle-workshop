//! Plays a profile with mods: KHMelonMix opens a copy of the ROM that has them.

use moogle_adapter_ds::{ModdedGame, Rom, is_saved_game};
use moogle_domain::{InstallationId, ProfileId};
use moogle_library::{ModLibrary, ModProfile};
use moogle_mod_package::PackageLimits;
use moogle_product_catalog::{DAYS_DS, DS_EDITION, RECODED_DS};
use moogle_profile_planner::prepare_profile_plan_with_progress;
use std::fs;
use std::path::{Path, PathBuf};
use tempfile::NamedTempFile;

use super::Result;
use super::jobs::Job;
use crate::library::storage::Storage;
use crate::library::store::app_library_store;

const SETTINGS: &str = "melonDS.toml";
/// Where the settings are on Linux and macOS, unless they are beside the program.
const SETTINGS_FOLDER: &str = "khDaysMM";
const MAX_SETTINGS_BYTES: u64 = 4 * 1024 * 1024;

/// What the player wants to play.
pub(super) struct Played<'a> {
    pub(super) profile: &'a str,
    pub(super) game: &'a str,
    /// The ROM of the player.
    pub(super) original: &'a Path,
    /// The folder of the emulator.
    pub(super) emulator: &'a Path,
}

/// The ROM to open. Without mods, it is the one of the player.
pub(super) fn rom_of_profile(
    app: &tauri::AppHandle,
    job: &Job,
    played: &Played<'_>,
) -> Result<PathBuf> {
    let library = app_library_store(app)?
        .load()
        .map_err(|error| error.to_string())?;
    let storage = Storage::read(app)?;
    prepare(&library, &storage, job, played)
}

pub(super) fn prepare(
    library: &ModLibrary,
    storage: &Storage,
    job: &Job,
    played: &Played<'_>,
) -> Result<PathBuf> {
    let profile = find_profile(library, played)?;
    if !profile.mods.iter().any(|entry| entry.enabled) {
        return Ok(played.original.to_owned());
    }
    storage.require_folder()?;
    let planned = prepare_profile_plan_with_progress(
        library,
        profile.id,
        InstallationId::new(),
        &PackageLimits::default(),
        &mut |done, total| job.report("verifying-packages", done, total),
    )
    .map_err(|error| error.to_string())?;
    let outcome = planned
        .outcome
        .ok_or("Resolve profile compatibility problems before installing.")?;
    let rom = Rom::open(played.original).map_err(|error| error.to_string())?;
    planned
        .packages
        .check_installation(&rom.fingerprint())
        .map_err(|error| error.to_string())?;
    let game = modded_game(storage, played.game, profile.id);
    let copy = game
        .prepare(&rom, &outcome.plan, &planned.packages, &mut |event| {
            job.report(event.phase, event.completed, event.total)
        })
        .map_err(|error| error.to_string())?;
    game.start_saved_game(&rom, saves_folder(played.emulator).as_deref())
        .map_err(|error| error.to_string())?;
    Ok(copy)
}

fn find_profile<'a>(library: &'a ModLibrary, played: &Played<'_>) -> Result<&'a ModProfile> {
    let profiles = &library.profiles;
    let profile = profiles
        .iter()
        .find(|profile| profile.id.to_string() == played.profile)
        .ok_or("Profile not found")?;
    let is_for_game = profile
        .game
        .as_ref()
        .is_some_and(|game| game.as_str() == played.game);
    if !is_for_game || profile.edition.as_str() != DS_EDITION {
        return Err("The profile edition does not match the selected game installation.".into());
    }
    Ok(profile)
}

fn modded_game(storage: &Storage, game: &str, profile: ProfileId) -> ModdedGame {
    let name = if game == RECODED_DS {
        "recoded"
    } else {
        "days"
    };
    ModdedGame::new(storage.ds_games(), format!("{name}-{profile}"))
}

/// The folder that the player chose in the emulator for the saved games. Usually there is none,
/// and they are beside each ROM.
fn saves_folder(emulator: &Path) -> Option<PathBuf> {
    let path = settings_file(emulator)?;
    if fs::metadata(&path).ok()?.len() > MAX_SETTINGS_BYTES {
        return None;
    }
    let settings: toml::Table = fs::read_to_string(path).ok()?.parse().ok()?;
    let folder = settings.get("Instance0")?.get("SaveFilePath")?.as_str()?;
    (!folder.is_empty()).then(|| emulator.join(folder))
}

fn settings_file(emulator: &Path) -> Option<PathBuf> {
    let beside = emulator.join(SETTINGS);
    if beside.is_file() || cfg!(windows) {
        return Some(beside);
    }
    Some(dirs::preference_dir()?.join(SETTINGS_FOLDER).join(SETTINGS))
}

/// Deletes the copy of the ROM of a deleted profile. Its saved game stays in the folder.
pub(crate) fn forget_profile(app: &tauri::AppHandle, profile: ProfileId) {
    if let Ok(storage) = Storage::read(app) {
        for game in [DAYS_DS, RECODED_DS] {
            // If it cannot be deleted, it only takes up space.
            let _ = modded_game(&storage, game, profile).remove_copy();
        }
    }
}

/// Copies the saved games to another folder of the mods. The copies of the ROM can be made again.
/// Returns the files that are not needed any more in the old folder.
pub(crate) fn copy_saved_games(from: &Path, to: &Path) -> Result<Vec<PathBuf>> {
    let mut old = Vec::new();
    if !from.is_dir() {
        return Ok(old);
    }
    let mut copy = || -> std::io::Result<()> {
        fs::create_dir_all(to)?;
        if from.canonicalize()? == to.canonicalize()? {
            return Ok(());
        }
        for entry in fs::read_dir(from)? {
            let entry = entry?;
            let path = entry.path();
            if !entry.file_type()?.is_file() {
                continue;
            }
            if is_saved_game(&path) {
                let mut copy = NamedTempFile::new_in(to)?;
                std::io::copy(&mut fs::File::open(&path)?, copy.as_file_mut())?;
                copy.as_file().sync_all()?;
                copy.persist(to.join(entry.file_name()))?;
            }
            old.push(path);
        }
        Ok(())
    };
    copy().map_err(|error| error.to_string())?;
    Ok(old)
}
