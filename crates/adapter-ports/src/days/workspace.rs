//! The folder next to `mods` where the mods of the other profiles wait.

use std::fs::{self, File, TryLockError};
use std::path::{Path, PathBuf};
use tempfile::TempDir;

use crate::error::{Error, Result};
use crate::files::has_folder;

pub(crate) const WORKSPACE: &str = ".moogle-workshop-mods";
const TEMPORARY: &str = "new-";
const LOCK: &str = "lock";

pub(super) struct Workspace {
    pub(super) path: PathBuf,
    /// Two windows of the application cannot change the mods at the same time.
    lock: File,
}

impl Workspace {
    pub(super) fn open(root: &Path) -> Result<Self> {
        let path = root.join(WORKSPACE);
        if !has_folder(&path)? {
            fs::create_dir(&path)?;
        }
        let lock = File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(path.join(LOCK))?;
        match lock.try_lock() {
            Ok(()) => {}
            Err(TryLockError::WouldBlock) => return Err(Error::Busy),
            Err(TryLockError::Error(error)) => return Err(error.into()),
        }
        // What was left if the application was closed halfway.
        for entry in fs::read_dir(&path)?.flatten() {
            if entry.file_name().to_string_lossy().starts_with(TEMPORARY) {
                let _ = fs::remove_dir_all(entry.path());
            }
        }
        Ok(Self { path, lock })
    }

    /// A folder that is deleted at the end.
    pub(super) fn temporary(&self) -> Result<TempDir> {
        Ok(tempfile::Builder::new()
            .prefix(TEMPORARY)
            .tempdir_in(&self.path)?)
    }

    /// Only when it is empty.
    pub(super) fn delete(self) -> Result<()> {
        drop(self.lock);
        fs::remove_file(self.path.join(LOCK))?;
        let _ = fs::remove_dir(&self.path);
        Ok(())
    }
}
