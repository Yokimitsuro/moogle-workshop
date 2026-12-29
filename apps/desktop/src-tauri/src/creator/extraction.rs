//! Takes the files of a game to a folder of the player, who can edit them there.

use moogle_adapter_pc::{BuildEvent, Error, PcAdapter, has_changed_packages};
use moogle_domain::InstallationId;
use moogle_mod_creator::Progress;
use serde::Serialize;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use tauri_plugin_opener::OpenerExt as _;

use super::progress_of;
use crate::host::display_path;
use crate::imports::jobs::{CANCELLED, Job};
use crate::library::mods_folder::check_folder;

const NO_SPACE: &str = "not enough free space";

/// What the game takes once it is extracted, in bytes.
#[derive(Debug, Serialize)]
pub(crate) struct ExtractionSize {
    original: u64,
    remastered: u64,
}

#[derive(Debug, Serialize)]
pub(crate) struct ExtractedGame {
    folder: String,
    files: usize,
    /// Files of the game that nobody knows how to extract yet.
    missing: usize,
}

/// Nothing when the game cannot be extracted.
#[tauri::command]
pub(crate) fn extraction_size(game: &str) -> Option<ExtractionSize> {
    let size = moogle_adapter_pc::extraction_size(game)?;
    Some(ExtractionSize {
        original: size.original,
        remastered: size.remastered,
    })
}

/// Extracts the game to a new folder inside `destination`. If it was stopped before, it goes on
/// from there, and the files that the player edited stay.
#[tauri::command]
pub(crate) async fn extract_game(
    app: tauri::AppHandle,
    game: String,
    root: PathBuf,
    destination: String,
    with_remastered: bool,
    operation_id: String,
) -> Result<ExtractedGame, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let job = Job::start(&app, operation_id)?;
        let destination = check_folder(&destination)?;
        extract(
            &game,
            &root,
            &destination,
            with_remastered,
            &progress_of(&job),
        )
    })
    .await
    .map_err(|error| error.to_string())?
}

/// Opens a folder of the player in the file explorer.
#[tauri::command(async)]
pub(crate) fn open_files_folder(app: tauri::AppHandle, folder: PathBuf) -> Result<(), String> {
    if !folder.is_absolute() || !folder.is_dir() {
        return Err(moogle_mod_creator::Error::NoFolder.to_string());
    }
    app.opener()
        .open_path(display_path(&folder), None::<&str>)
        .map_err(|error| error.to_string())
}

fn extract(
    game: &str,
    root: &Path,
    destination: &Path,
    with_remastered: bool,
    progress: Progress<'_>,
) -> Result<ExtractedGame, String> {
    if has_changed_packages(root).map_err(|error| text_of(&error))? {
        return Err("The files of the game have mods.".into());
    }
    let id = InstallationId::new();
    let adapter = PcAdapter::open(game, root, "dt", id, &mut |event| {
        progress("reading-game", event.completed, event.total)
    })
    .map_err(|error| text_of(&error))?;
    let folder = folder_for(game, destination)?;
    let size = size_on_disk(game, with_remastered);
    if !folder.exists() {
        let free = fs2::available_space(destination).map_err(|error| error.to_string())?;
        if free < size {
            return Err(NO_SPACE.into());
        }
    }
    fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
    // The player sees how much of that size is done.
    let observer = &mut |event: BuildEvent| {
        progress(
            event.phase,
            part_of(size, event.completed, event.total),
            size,
        )
    };
    let extracted = adapter
        .extract(&folder, with_remastered, observer)
        .map_err(|error| text_of(&error))?;
    Ok(ExtractedGame {
        folder: display_path(&folder),
        files: extracted.files,
        missing: extracted.missing,
    })
}

/// Each game has its own folder. The player can also choose that one directly.
fn folder_for(game: &str, destination: &Path) -> Result<PathBuf, String> {
    let game = moogle_product_catalog::game_by_id(game)
        .ok_or_else(|| moogle_mod_creator::Error::UnknownGame.to_string())?;
    let name = game.folder_name();
    let is_the_folder = destination
        .file_name()
        .is_some_and(|last| last == name.as_str());
    if is_the_folder {
        Ok(destination.to_owned())
    } else {
        Ok(destination.join(name))
    }
}

fn size_on_disk(game: &str, with_remastered: bool) -> u64 {
    moogle_adapter_pc::extraction_size(game).map_or(0, |size| {
        size.original + if with_remastered { size.remastered } else { 0 }
    })
}

fn part_of(size: u64, done: u64, total: u64) -> u64 {
    let part = u128::from(size) * u128::from(done.min(total)) / u128::from(total.max(1));
    u64::try_from(part).unwrap_or(size)
}

fn text_of(error: &Error) -> String {
    match error {
        Error::Cancelled => CANCELLED.into(),
        Error::Io(error) if error.kind() == ErrorKind::StorageFull => NO_SPACE.into(),
        error => error.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_game_has_its_own_folder() {
        let folder = |destination: &str| folder_for("kh2-final-mix", Path::new(destination));
        let expected = Path::new("mods").join("KINGDOM HEARTS II FINAL MIX");
        assert_eq!(folder("mods").unwrap(), expected);
        assert_eq!(folder(expected.to_str().unwrap()).unwrap(), expected);
        assert!(folder_for("other", Path::new("mods")).is_err());
    }

    #[test]
    fn only_the_games_of_the_collections_have_a_size() {
        assert!(extraction_size("kh2-final-mix").is_some());
        assert!(extraction_size("kh3-remind").is_none());
        assert!(extraction_size("kh-coded").is_none());
    }

    #[test]
    fn the_progress_ends_with_the_whole_size() {
        assert_eq!(part_of(45_000, 0, 16), 0);
        assert_eq!(part_of(45_000, 4, 16), 11_250);
        assert_eq!(part_of(45_000, 16, 16), 45_000);
        assert_eq!(part_of(45_000, 0, 0), 0);
        assert_eq!(part_of(u64::MAX, 7, 7), u64::MAX);
        assert!(size_on_disk("kh2-final-mix", true) > size_on_disk("kh2-final-mix", false));
    }

    #[test]
    fn a_full_disk_and_a_cancellation_are_explained() {
        let full = std::io::Error::from(ErrorKind::StorageFull);
        assert_eq!(text_of(&Error::Io(full)), NO_SPACE);
        assert_eq!(text_of(&Error::Cancelled), CANCELLED);
    }
}
