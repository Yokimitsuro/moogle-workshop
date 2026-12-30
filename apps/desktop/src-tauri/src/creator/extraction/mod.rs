//! Takes the files of a game to a folder of the player, who can edit them there.

mod collection;
mod melody;
mod unreal;

use moogle_adapter_api::BuildEvent;
use moogle_extraction::Extracted;
use moogle_mod_creator::Progress;
use moogle_product_catalog::MELODY;
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};
use tauri_plugin_opener::OpenerExt as _;

pub(super) use melody::text_of as text_of_melody;

use super::{NO_SPACE, progress_of};
use crate::imports::jobs::Job;
use crate::system::folders::check_folder;
use crate::system::host::display_path;

const HAS_MODS: &str = "The files of the game have mods.";
const NEEDS_KEY: &str = "the files of the game need their key";

type Result<T> = std::result::Result<T, String>;

/// What the player must know before extracting a game.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub(crate) struct ExtractionInfo {
    /// What the files take, in bytes. Nobody knows it before reading some games.
    original: Option<u64>,
    /// The high-definition files, which are optional.
    remastered: Option<u64>,
    /// The game is encrypted, and only the player can have the key.
    key: Option<KeyKind>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
enum KeyKind {
    Aes,
    Password,
}

#[derive(Debug, Serialize)]
pub(crate) struct ExtractedGame {
    folder: String,
    files: usize,
    /// Files of the game that nobody knows how to extract yet.
    missing: usize,
}

/// Which game, and where it is.
struct Game<'a> {
    id: &'a str,
    root: &'a Path,
    /// It is only used now. It is never saved.
    key: Option<&'a str>,
}

/// Nothing when the game cannot be extracted.
#[tauri::command]
pub(crate) fn extraction_info(game: &str) -> Option<ExtractionInfo> {
    if let Some(size) = moogle_adapter_pc::extraction_size(game) {
        return Some(ExtractionInfo {
            original: Some(size.original),
            remastered: Some(size.remastered),
            key: None,
        });
    }
    let (original, key) = if game == MELODY {
        (Some(melody::SIZE), KeyKind::Password)
    } else if moogle_adapter_unreal_pak::edition_for_game(game).is_some() {
        (None, KeyKind::Aes)
    } else {
        return None;
    };
    Some(ExtractionInfo {
        original,
        remastered: None,
        key: Some(key),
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
    key: Option<String>,
    operation_id: String,
) -> Result<ExtractedGame> {
    tauri::async_runtime::spawn_blocking(move || {
        let job = Job::start(&app, operation_id)?;
        let destination = check_folder(&destination)?;
        let progress = progress_of(&job);
        let game = Game {
            id: &game,
            root: &root,
            key: key.as_deref(),
        };
        let info = extraction_info(game.id)
            .ok_or_else(|| moogle_mod_creator::Error::UnknownGame.to_string())?;
        let (folder, extracted) = match info.key {
            None => collection::extract(&game, &destination, with_remastered, &progress),
            Some(KeyKind::Aes) => unreal::extract(&game, &destination, &progress),
            Some(KeyKind::Password) => melody::extract(&game, &destination, &progress),
        }?;
        Ok(ExtractedGame {
            folder: display_path(&folder),
            files: extracted.files,
            missing: extracted.missing,
        })
    })
    .await
    .map_err(|error| error.to_string())?
}

/// Opens a folder of the player in the file explorer.
#[tauri::command(async)]
pub(crate) fn open_files_folder(app: tauri::AppHandle, folder: PathBuf) -> Result<()> {
    if !folder.is_absolute() || !folder.is_dir() {
        return Err(moogle_mod_creator::Error::NoFolder.to_string());
    }
    app.opener()
        .open_path(display_path(&folder), None::<&str>)
        .map_err(|error| error.to_string())
}

/// Where the files go, and how many there are.
type Done = (PathBuf, Extracted);

/// Sends each step to the window.
fn observer(progress: Progress<'_>) -> impl FnMut(BuildEvent) -> bool + '_ {
    move |event| progress(event.phase, event.completed, event.total)
}

/// Makes the folder for the files, which will take `size` bytes.
fn prepare_folder(game: &str, destination: &Path, size: u64) -> Result<PathBuf> {
    let folder = folder_for(game, destination)?;
    if !folder.exists() {
        let free = fs2::available_space(destination).map_err(|error| error.to_string())?;
        if free < size {
            return Err(NO_SPACE.into());
        }
    }
    fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
    Ok(folder)
}

/// Each game has its own folder. The player can also choose that one directly.
fn folder_for(game: &str, destination: &Path) -> Result<PathBuf> {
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
    fn some_games_need_a_key() {
        let key = |game| extraction_info(game).map(|info| info.key);
        assert_eq!(key("kh2-final-mix"), Some(None));
        assert_eq!(key("kh3-remind"), Some(Some(KeyKind::Aes)));
        assert_eq!(key("kh-0.2-birth-by-sleep"), Some(Some(KeyKind::Aes)));
        assert_eq!(key(MELODY), Some(Some(KeyKind::Password)));
        // Their files are already in their folder.
        assert_eq!(key("kh-coded"), None);
    }
}
