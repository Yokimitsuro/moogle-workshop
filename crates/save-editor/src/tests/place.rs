//! A folder for the files of a test.

use std::fs;
use std::path::{Path, PathBuf};

use super::samples::DATE;
use crate::error::Result;
use crate::{Backups, Changes, SaveFile, Target};

pub(super) struct Place {
    pub(super) folder: tempfile::TempDir,
    pub(super) backups: Backups,
}

impl Place {
    pub(super) fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        Self {
            backups: Backups::new(folder.path().join("copies")),
            folder,
        }
    }

    pub(super) fn file(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.folder.path().join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, bytes).unwrap();
        path
    }

    pub(super) fn change(&self, path: &Path, name: &str, id: &str, value: u32) -> Result<()> {
        let mut file = SaveFile::open(path)?;
        let changes = Changes::from([(id.to_owned(), value)]);
        file.change(name, &changes, DATE)?;
        file.save(&self.backups)
    }

    pub(super) fn copy(&self, from: (&Path, &str), to: &Path, target: &Target) -> Result<String> {
        let source = SaveFile::open(from.0)?;
        let mut file = SaveFile::open(to)?;
        let name = file.copy_from(&source, from.1, target, DATE + 5)?;
        file.save(&self.backups)?;
        Ok(name)
    }
}

pub(super) fn replace(name: &str) -> Target {
    Target::Replace(name.to_owned())
}
