//! Where the big files are: the mods, and the files that are prepared from them to play.

use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use tauri::Manager as _;

const SETTINGS: &str = "mods-folder.json";
const PREPARED: &str = "pc-hd-profile-cache";
const DS_GAMES: &str = "khmelonmix-profiles";

/// The saved choice.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Choice {
    /// Without it, the files are in the folders of the application.
    folder: Option<PathBuf>,
    /// Prepared files of the folders used before. A game can still read them.
    old_prepared: Vec<PathBuf>,
}

/// The folders of the files that Panacea reads.
#[derive(Debug, Clone, Default)]
pub(crate) struct PreparedFolders {
    pub(crate) current: PathBuf,
    /// The files for a game are deleted from here the next time that it is prepared.
    pub(crate) old: Vec<PathBuf>,
}

#[derive(Debug, Clone)]
pub(crate) struct Storage {
    data: PathBuf,
    cache: PathBuf,
    choice: Choice,
}

impl Storage {
    pub(crate) fn read(app: &tauri::AppHandle) -> Result<Self, String> {
        let paths = app.path();
        let data = paths.app_data_dir().map_err(|error| error.to_string())?;
        let cache = paths.app_cache_dir().map_err(|error| error.to_string())?;
        Ok(Self::open(data, cache))
    }

    /// A choice that cannot be read is like none: the library knows where each mod is.
    pub(crate) fn open(data: PathBuf, cache: PathBuf) -> Self {
        let mut choice = fs::read(data.join(SETTINGS))
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Choice>(&bytes).ok())
            .unwrap_or_default();
        choice.folder = choice.folder.filter(|folder| folder.is_absolute());
        choice.old_prepared.retain(|folder| folder.is_absolute());
        Self {
            data,
            cache,
            choice,
        }
    }

    pub(crate) fn chosen(&self) -> Option<&Path> {
        self.choice.folder.as_deref()
    }

    pub(crate) fn packages(&self) -> PathBuf {
        self.chosen().unwrap_or(&self.data).join("packages")
    }

    /// The mods are read and checked here before they are added.
    pub(crate) fn import_staging(&self) -> PathBuf {
        self.chosen().unwrap_or(&self.data).join("import-staging")
    }

    /// The Nintendo DS games with mods, and the saved game of each profile.
    pub(crate) fn ds_games(&self) -> PathBuf {
        self.chosen().unwrap_or(&self.data).join(DS_GAMES)
    }

    pub(crate) fn prepared(&self) -> PreparedFolders {
        PreparedFolders {
            current: self.chosen().unwrap_or(&self.cache).join(PREPARED),
            old: self.choice.old_prepared.clone(),
        }
    }

    /// Fails if the disk of the chosen folder is not connected.
    pub(crate) fn require_folder(&self) -> Result<(), String> {
        match self.chosen() {
            Some(folder) if !folder.is_dir() => {
                Err(format!("The mods folder is missing: {}", folder.display()))
            }
            _ => Ok(()),
        }
    }

    /// The same folders with another choice. It is not saved.
    pub(super) fn with_folder(&self, folder: Option<PathBuf>) -> Self {
        let mut next = self.clone();
        next.choice.folder = folder;
        let old = std::mem::take(&mut next.choice.old_prepared);
        let current = next.prepared().current;
        next.choice.old_prepared = old
            .into_iter()
            .chain([self.prepared().current])
            .filter(|folder| *folder != current && folder.is_dir())
            .collect();
        next
    }

    pub(super) fn save(&self) -> Result<(), String> {
        let write = || -> std::io::Result<()> {
            fs::create_dir_all(&self.data)?;
            let mut file = tempfile::NamedTempFile::new_in(&self.data)?;
            serde_json::to_writer(&mut file, &self.choice)?;
            file.flush()?;
            file.as_file().sync_all()?;
            file.persist(self.data.join(SETTINGS))?;
            Ok(())
        };
        write().map_err(|error| error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_choice_is_remembered_with_the_folders_used_before() {
        let temp = tempfile::tempdir().unwrap();
        let (data, cache) = (temp.path().join("data"), temp.path().join("cache"));
        let chosen = temp.path().join("mods");
        let usual = Storage::open(data.clone(), cache.clone());
        assert_eq!(usual.packages(), data.join("packages"));
        assert_eq!(usual.prepared().current, cache.join(PREPARED));

        fs::create_dir_all(cache.join(PREPARED)).unwrap();
        usual.with_folder(Some(chosen.clone())).save().unwrap();
        let moved = Storage::open(data.clone(), cache.clone());
        assert_eq!(moved.packages(), chosen.join("packages"));
        assert_eq!(moved.import_staging(), chosen.join("import-staging"));
        assert_eq!(moved.prepared().current, chosen.join(PREPARED));
        assert_eq!(moved.ds_games(), chosen.join(DS_GAMES));
        assert_eq!(moved.prepared().old, [cache.join(PREPARED)]);
        assert!(moved.require_folder().unwrap_err().contains("mods"));
        fs::create_dir_all(&chosen).unwrap();
        moved.require_folder().unwrap();

        // The folder in use is never one of the old ones.
        let back = moved.with_folder(None);
        assert_eq!(back.prepared().current, cache.join(PREPARED));
        assert!(back.prepared().old.is_empty());
    }

    #[test]
    fn a_damaged_choice_is_ignored() {
        let temp = tempfile::tempdir().unwrap();
        for text in ["not json", r#"{"folder":"relative"}"#] {
            fs::write(temp.path().join(SETTINGS), text).unwrap();
            let storage = Storage::open(temp.path().into(), temp.path().into());
            assert_eq!(storage.chosen(), None);
        }
    }
}
