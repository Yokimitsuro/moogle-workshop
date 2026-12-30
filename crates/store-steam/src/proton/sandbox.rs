//! Steam from Flatpak has a folder of its own, and sees it as the home of the user.

use moogle_domain::Flatpak;
use std::path::{Path, PathBuf};

const APPLICATION: &str = "com.valvesoftware.Steam";

pub(super) struct Sandbox {
    folder: PathBuf,
    home: PathBuf,
}

impl Sandbox {
    /// `None` when this Steam was never opened.
    pub(super) fn of(home: &Path) -> Option<Self> {
        let folder = home.join(".var/app").join(APPLICATION);
        folder.is_dir().then(|| Self {
            folder,
            home: home.to_owned(),
        })
    }

    pub(super) fn contains(&self, path: &Path) -> bool {
        path.starts_with(&self.folder)
    }

    /// Where a path written by this Steam really is. Steam also sees it in that place.
    pub(super) fn real(&self, path: &Path) -> PathBuf {
        if self.contains(path) {
            return path.to_owned();
        }
        path.strip_prefix(&self.home)
            .map_or_else(|_| path.to_owned(), |rest| self.folder.join(rest))
    }

    /// Nothing else has to be opened to the game, because Steam already sees the collection.
    pub(super) fn with_folders(folders: &[&Path]) -> Flatpak {
        Flatpak {
            application: APPLICATION,
            folders: folders.iter().map(|folder| folder.to_path_buf()).collect(),
            joins: None,
        }
    }
}
