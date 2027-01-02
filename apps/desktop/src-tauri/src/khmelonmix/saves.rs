//! The saved games of the emulator: the ones of the player, and the one of each profile with mods.

use moogle_adapter_ds::{is_saved_game, saved_game_of};
use moogle_external_tools::khmelonmix as tool;
use moogle_library::ModLibrary;
use moogle_product_catalog::{DAYS_DS, DS_EDITION, RECODED_DS};
use std::fs;
use std::path::{Path, PathBuf};
use tempfile::NamedTempFile;

use super::Result;
use super::config::load_config;
use super::mods::modded_game;
use super::paths::{installation_root, tool_executable};
use super::program::folder_of;
use crate::library::storage::Storage;

const SETTINGS: &str = "melonDS.toml";
/// Where the settings are on Linux and macOS, unless they are beside the program.
const SETTINGS_FOLDER: &str = "khDaysMM";
const MAX_SETTINGS_BYTES: u64 = 4 * 1024 * 1024;

/// A file of the emulator with the saves of a game.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct SavedGame {
    pub(crate) game: &'static str,
    /// The name of the profile, when it is only for it.
    pub(crate) profile: Option<String>,
    pub(crate) file: PathBuf,
}

/// There are none when the emulator is not installed.
pub(crate) fn saved_games(app: &tauri::AppHandle, library: &ModLibrary) -> Result<Vec<SavedGame>> {
    let config = load_config(app)?;
    let Some(installation) = &config.active_installation else {
        return Ok(Vec::new());
    };
    let Ok(root) = installation_root(installation.mode, Path::new(&installation.root)) else {
        return Ok(Vec::new());
    };
    let program = tool_executable(installation.mode, &root)?;
    let roms = config.rom_directory(installation, &root);
    let roms = roms.and_then(|folder| tool::inspect_rom_directory(&folder).ok());
    let roms = roms.map(|roms| [(DAYS_DS, roms.days), (RECODED_DS, roms.recoded)]);
    let roms = roms.into_iter().flatten();
    let roms = roms.filter_map(|(game, rom)| Some((game, rom?.path)));
    let storage = Storage::read(app)?;
    Ok(find(
        library,
        &storage,
        folder_of(&program)?,
        roms.collect(),
    ))
}

pub(super) fn find(
    library: &ModLibrary,
    storage: &Storage,
    emulator: &Path,
    roms: Vec<(&'static str, PathBuf)>,
) -> Vec<SavedGame> {
    let saves = saves_folder(emulator);
    let saves = saves.as_deref();
    let own = roms.into_iter().map(|(game, rom)| SavedGame {
        game,
        profile: None,
        file: saved_game_of(&rom, saves),
    });
    let profiles = library.profiles.iter();
    let of_profiles = profiles.filter_map(|profile| {
        let played = profile.game.as_ref()?.as_str();
        let mut games = [DAYS_DS, RECODED_DS].into_iter();
        let game = games.find(|game| *game == played && profile.edition.as_str() == DS_EDITION)?;
        Some(SavedGame {
            game,
            profile: Some(profile.name.clone()),
            file: modded_game(storage, game, profile.id).saved_game(saves),
        })
    });
    let all = own.chain(of_profiles);
    all.filter(|saved| saved.file.is_file()).collect()
}

/// The folder that the player chose in the emulator for the saved games. Usually there is none,
/// and they are beside each ROM.
pub(super) fn saves_folder(emulator: &Path) -> Option<PathBuf> {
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
