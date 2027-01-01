//! Replaces and adds files of a game, and puts the original ones back.

mod cleanup;
mod error;
mod events;
mod history;
mod inspect;
mod install;
mod open;
mod record;
mod rollback;
mod shared;
#[cfg(test)]
mod tests;

use crate::disk::KnownFiles;
use moogle_domain::InstallationId;
use std::fs::File;
use std::path::PathBuf;

pub use error::InstallError;
pub use events::{InstallControl, InstallEvent};
pub use inspect::{InspectedFile, Inspection};
pub use open::InstallerScope;
pub use shared::{SharedFile, SharedFiles};

/// An open installation. The game is locked for other installers until this is dropped.
///
/// No other program should change the files of the game meanwhile. See
/// `docs/filesystem-transactions.md`.
pub struct FileInstaller {
    root: PathBuf,
    workspace: PathBuf,
    installation: InstallationId,
    shared: SharedFiles,
    known: KnownFiles,
    _lock: File,
    #[cfg(test)]
    available_override: Option<u64>,
}

impl FileInstaller {
    pub fn installation_id(&self) -> InstallationId {
        self.installation
    }

    fn check_space(&self, required: u64) -> Result<(), InstallError> {
        let available = fs2::available_space(&self.root)?;
        #[cfg(test)]
        let available = self.available_override.unwrap_or(available);
        if available < required {
            return Err(InstallError::Space {
                required,
                available,
            });
        }
        Ok(())
    }
}
