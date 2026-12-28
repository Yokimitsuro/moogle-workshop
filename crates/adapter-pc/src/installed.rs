//! What the installed profile has changed in the game.

use moogle_domain::Digest;
use moogle_transaction::{FileInstaller, InstallControl, InstallEvent, TransactionState};
use std::path::Path;

use crate::error::Result;
use crate::lua_backend::{managed_originals, shared_file};

/// The files that the profile put in the game folder.
#[derive(Debug)]
pub struct InstalledFiles {
    /// The digest that each file had before, or nothing if it is new.
    pub originals: Vec<(String, Option<Digest>)>,
    /// Nobody has changed them since then.
    pub intact: bool,
}

impl Default for InstalledFiles {
    /// The game is as it came.
    fn default() -> Self {
        Self {
            originals: Vec::new(),
            intact: true,
        }
    }
}

/// Opens the record of the installed profiles, if there is one. Other mod managers may write
/// the settings that they share with this one.
pub fn open_installer(root: &Path) -> Result<Option<FileInstaller>> {
    let mut installer = FileInstaller::open_existing(root)?;
    if let Some(installer) = &mut installer {
        installer.set_shared_files(shared_file);
    }
    Ok(installer)
}

pub fn inspect_installed(
    installer: &FileInstaller,
    observer: &mut dyn FnMut(InstallEvent) -> InstallControl,
) -> Result<InstalledFiles> {
    let mut files = InstalledFiles::default();
    for journal in installer.transactions()? {
        if journal.state() == TransactionState::Committed {
            let inspection = installer.inspect_committed(journal.id, observer)?;
            files.intact &= inspection.intact;
            files.originals.extend(managed_originals(inspection));
        }
    }
    Ok(files)
}

/// The installed profile changed the packages of the game, so they are not the original ones.
pub fn has_changed_packages(root: &Path) -> Result<bool> {
    let Some(installer) = FileInstaller::open_existing(root)? else {
        return Ok(false);
    };
    let is_package = |path: &Path| {
        path.extension().is_some_and(|extension| {
            extension.eq_ignore_ascii_case("hed") || extension.eq_ignore_ascii_case("pkg")
        })
    };
    Ok(installer
        .transactions()?
        .iter()
        .filter(|journal| journal.state() != TransactionState::RolledBack)
        .flat_map(|journal| &journal.entries)
        .any(|entry| is_package(entry.destination.as_path())))
}
