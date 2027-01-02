//! Shows the saves of the player, changes them, and copies them to another place.

pub(crate) mod found;

use moogle_save_editor::{Backups, Changes, EditError, Kind, SaveFile, SectionView, Slot, Target};
use moogle_saved_games::microsoft;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::play::saves::{require_idle, vault};

type Result<T> = std::result::Result<T, String>;

/// Next to the saves of the profiles.
const COPIES: &str = "edited";

/// The saves of a file, or of a folder.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct FileView {
    path: String,
    /// The only game that the file can have. A memory card can have any of them.
    game: Option<&'static str>,
    slots: Vec<Slot>,
    /// The kind of save that can be added without losing another one.
    new_slot: Option<Kind>,
    read_only: bool,
    can_undo: bool,
}

/// One save of a file.
#[derive(Debug, Deserialize)]
pub(crate) struct SlotPlace {
    path: String,
    slot: String,
    /// The one that the save had when the player saw it.
    mark: String,
}

impl SlotPlace {
    /// Fails when the game, or someone else, has saved there since the player saw it.
    fn check(&self, file: &SaveFile) -> Result<()> {
        file.expect(&self.slot, &self.mark).map_err(explain)
    }
}

fn explain(error: impl std::fmt::Display) -> String {
    error.to_string()
}

fn local(path: &str) -> Result<PathBuf> {
    let is_long = path.len() > 4096;
    let path = PathBuf::from(path);
    if is_long || !path.is_absolute() {
        return Err("This path cannot be used".into());
    }
    Ok(path)
}

fn open(path: &str) -> Result<SaveFile> {
    SaveFile::open(&local(path)?).map_err(explain)
}

fn backups(app: &tauri::AppHandle) -> Result<Backups> {
    Ok(Backups::new(vault(app)?.folder().join(COPIES)))
}

fn view(file: &SaveFile, backups: &Backups) -> FileView {
    FileView {
        path: file.path().to_string_lossy().into_owned(),
        game: file.game(),
        slots: file.slots(),
        new_slot: file.new_slot(),
        read_only: file.is_read_only() || microsoft::is_inside(file.path()),
        can_undo: backups.can_undo(file.path()),
    }
}

/// Changes a file, and says how it is after it.
fn edit(
    app: &tauri::AppHandle,
    path: &str,
    change: impl FnOnce(&mut SaveFile, i64) -> Result<()>,
) -> Result<FileView> {
    require_idle(app)?;
    let mut file = open(path)?;
    let path = file.path().to_owned();
    if microsoft::is_inside(&path) {
        return Err(explain(EditError::ReadOnly));
    }
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    let now = now.map_or(0, |now| now.as_secs().cast_signed());
    change(&mut file, now)?;
    let backups = backups(app)?;
    file.save(&backups).map_err(explain)?;
    let file = SaveFile::open(&path).map_err(explain)?;
    Ok(view(&file, &backups))
}

/// A file or a folder that the player chose, such as the memory card of a console. The copy of a
/// Nintendo Switch has a file for each game.
#[tauri::command(async)]
pub(crate) fn open_saves(app: tauri::AppHandle, path: String) -> Result<Vec<FileView>> {
    let files = SaveFile::open_all(&local(&path)?).map_err(explain)?;
    let backups = backups(&app)?;
    Ok(files.iter().map(|file| view(file, &backups)).collect())
}

/// What can be changed in a save.
#[tauri::command(async)]
pub(crate) fn save_sections(place: SlotPlace) -> Result<Vec<SectionView>> {
    let file = open(&place.path)?;
    place.check(&file)?;
    file.sections(&place.slot).map_err(explain)
}

#[tauri::command(async)]
pub(crate) fn change_save(
    app: tauri::AppHandle,
    place: SlotPlace,
    changes: Changes,
) -> Result<FileView> {
    edit(&app, &place.path, |file, now| {
        place.check(file)?;
        file.change(&place.slot, &changes, now).map_err(explain)
    })
}

/// Copies a save to the file `to`, that can be the same one. `replaced` is the mark of the save that is
/// lost.
#[tauri::command(async)]
pub(crate) fn copy_save(
    app: tauri::AppHandle,
    place: SlotPlace,
    to: String,
    target: Target,
    replaced: Option<String>,
) -> Result<FileView> {
    let from = open(&place.path)?;
    place.check(&from)?;
    edit(&app, &to, |file, now| {
        if let Target::Replace(name) = &target {
            let mark = replaced.unwrap_or_default();
            file.expect(name, &mark).map_err(explain)?;
        }
        let copied = file.copy_from(&from, &place.slot, &target, now);
        copied.map(|_| ()).map_err(explain)
    })
}

/// Writes a save in a new file for itself.
#[tauri::command(async)]
pub(crate) fn export_save(app: tauri::AppHandle, place: SlotPlace, to: String) -> Result<()> {
    let file = open(&place.path)?;
    place.check(&file)?;
    let (to, backups) = (local(&to)?, backups(&app)?);
    file.export(&place.slot, &to, &backups).map_err(explain)
}

/// Gives back what was there before the last change.
#[tauri::command(async)]
pub(crate) fn undo_save(app: tauri::AppHandle, path: String) -> Result<FileView> {
    require_idle(&app)?;
    let (path, backups) = (local(&path)?, backups(&app)?);
    backups.undo(&path).map_err(explain)?;
    Ok(view(&SaveFile::open(&path).map_err(explain)?, &backups))
}
