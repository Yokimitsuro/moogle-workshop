//! Where the tools are installed. The player can choose another folder.

use moogle_modding_tools::{Progress, System, ToolError, ToolFolder};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager as _};
use tauri_plugin_opener::OpenerExt as _;

use super::commands::{blocking, text};
use super::{Relocation, Result};
use crate::imports::jobs::Job;
use crate::system::folders::{ChosenFolder, check_folder, read_choice, save_choice};
use crate::system::host::display_path;

const SETTINGS: &str = "tools-folder.json";

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Choice {
    /// Without it, the tools are with the data of the application.
    folder: Option<PathBuf>,
}

#[derive(Debug, Clone)]
pub(super) struct Storage {
    data: PathBuf,
    choice: Choice,
}

impl Storage {
    pub(super) fn read(app: &AppHandle) -> Result<Self> {
        Ok(Self::open(app.path().app_data_dir().map_err(text)?))
    }

    fn open(data: PathBuf) -> Self {
        let mut choice: Choice = read_choice(&data.join(SETTINGS));
        choice.folder = choice.folder.filter(|folder| folder.is_absolute());
        Self { data, choice }
    }

    fn chosen(&self) -> Option<&Path> {
        self.choice.folder.as_deref()
    }

    fn all(&self) -> ToolFolder {
        ToolFolder::new(self.chosen().unwrap_or(&self.data).join("tools"))
    }

    /// Fails if the disk of the chosen folder is not connected.
    pub(super) fn tools(&self) -> Result<ToolFolder> {
        match self.chosen() {
            Some(folder) if !folder.is_dir() => Err(format!(
                "The tools folder is missing: {}",
                display_path(folder)
            )),
            _ => Ok(self.all()),
        }
    }

    /// Copies the tools to another folder. Without one, they go back to the usual one.
    fn copy_to(
        &self,
        folder: Option<PathBuf>,
        progress: &mut Progress<'_>,
    ) -> Result<(Self, Relocation)> {
        let next = Self {
            data: self.data.clone(),
            choice: Choice { folder },
        };
        let tools = self.all();
        let is_inside = |tools: PathBuf| {
            let chosen = next.chosen().and_then(|folder| folder.canonicalize().ok());
            chosen.is_some_and(|folder| folder.starts_with(tools))
        };
        if tools.root().canonicalize().is_ok_and(is_inside) {
            return Err("This folder cannot be used.".into());
        }
        let copies = tools.copy_to(&next.all(), progress).map_err(text)?;
        Ok((next, copies))
    }

    fn use_copies(&self, copies: Relocation) -> std::result::Result<(), ToolError> {
        copies.finish(|| save_choice(&self.data.join(SETTINGS), &self.choice))
    }

    fn describe(&self) -> ChosenFolder {
        let tools = self.all();
        ChosenFolder::new(self.chosen(), tools.root(), tools.size())
    }
}

/// `None` where no tool can be installed.
#[tauri::command(async)]
pub(crate) fn tools_folder(app: AppHandle) -> Result<Option<ChosenFolder>> {
    if System::current().is_none() {
        return Ok(None);
    }
    Ok(Some(Storage::read(&app)?.describe()))
}

#[tauri::command(async)]
pub(crate) fn open_tools_folder(app: AppHandle) -> Result<()> {
    let tools = Storage::read(&app)?.tools()?;
    fs::create_dir_all(tools.root()).map_err(text)?;
    app.opener()
        .open_path(display_path(tools.root()), None::<&str>)
        .map_err(text)
}

#[tauri::command]
pub(crate) async fn move_tools_folder(
    app: AppHandle,
    folder: Option<String>,
    operation_id: String,
) -> Result<ChosenFolder> {
    blocking(move || {
        // No tool can be installed while they are being moved.
        let job = Job::start(&app, operation_id)?;
        let current = Storage::read(&app)?;
        let folder = folder.map(|folder| check_folder(&folder)).transpose()?;
        if folder.as_deref() == current.chosen() {
            return Ok(current.describe());
        }
        job.keep_open();
        let (next, copies) = current.copy_to(folder, &mut |done, total| {
            job.progress("moving-tools", done, Some(total));
            job.check().is_ok()
        })?;
        job.commit()?;
        next.use_copies(copies).map_err(text)?;
        Ok(next.describe())
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn go(from: &Storage, folder: Option<PathBuf>) -> Result<Storage> {
        let (next, copies) = from.copy_to(folder, &mut |_, _| true)?;
        next.use_copies(copies).map_err(text)?;
        Ok(next)
    }

    #[test]
    fn the_chosen_folder_is_remembered() {
        let temp = tempfile::tempdir().unwrap();
        let (data, chosen) = (temp.path().join("data"), temp.path().join("chosen"));
        let usual = Storage::open(data.clone());
        assert_eq!(usual.tools().unwrap().root(), data.join("tools"));

        fs::create_dir_all(&chosen).unwrap();
        go(&usual, Some(chosen.clone())).unwrap();
        let moved = Storage::open(data.clone());
        assert_eq!(moved.tools().unwrap().root(), chosen.join("tools"));

        // Without its disk nothing works, but the usual folder can be used again.
        fs::remove_dir(&chosen).unwrap();
        assert!(moved.tools().unwrap_err().contains("chosen"));
        go(&moved, None).unwrap();
        assert_eq!(Storage::open(data).chosen(), None);
    }

    #[test]
    fn the_folder_cannot_be_inside_the_one_of_the_tools() {
        let temp = tempfile::tempdir().unwrap();
        let usual = Storage::open(temp.path().into());
        let inside = temp.path().join("tools/github.aqua.editor");
        fs::create_dir_all(&inside).unwrap();
        assert!(go(&usual, Some(inside)).is_err());
        assert_eq!(Storage::open(temp.path().into()).chosen(), None);
    }

    #[test]
    fn a_damaged_choice_is_ignored() {
        let temp = tempfile::tempdir().unwrap();
        for text in ["not json", r#"{"folder":"relative"}"#] {
            fs::write(temp.path().join(SETTINGS), text).unwrap();
            assert_eq!(Storage::open(temp.path().into()).chosen(), None);
        }
    }
}
