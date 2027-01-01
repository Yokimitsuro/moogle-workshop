//! Opens the workspace of an installation. Only one program can have it open.

use crate::disk::{
    ASSETS_WORKSPACE, KnownFiles, TOOLS_WORKSPACE, VIDEOS_WORKSPACE, WORKSPACE, is_missing, node,
    read_bounded, root, sync_directory,
};
use crate::installer::{FileInstaller, InstallError};
use moogle_domain::InstallationId;
use std::fs::{self, File};
use std::io::Write;
use std::path::Path;
use std::time::{Duration, Instant};

/// Looking at the state of a game holds the lock for a few milliseconds, so opening waits
/// this long before it says that the game is busy.
const LOCK_WAIT: Duration = Duration::from_secs(2);
const LOCK_RETRY: Duration = Duration::from_millis(20);
const OWNER: &str = "owner.json";
const MAX_OWNER_BYTES: u64 = 128;

/// What is installed. Each one has its own folder and its own lock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallerScope {
    Profiles,
    /// The videos of a profile. They are very large and do not change with the other files.
    Videos,
    ExternalTools,
    ExternalAssets,
}

impl InstallerScope {
    fn workspace(self) -> &'static str {
        match self {
            Self::Profiles => WORKSPACE,
            Self::Videos => VIDEOS_WORKSPACE,
            Self::ExternalTools => TOOLS_WORKSPACE,
            Self::ExternalAssets => ASSETS_WORKSPACE,
        }
    }
}

impl FileInstaller {
    /// Opens the workspace if it exists. It does not create or change anything.
    pub fn open_existing(installation_root: &Path) -> Result<Option<Self>, InstallError> {
        Self::open_existing_scoped(installation_root, InstallerScope::Profiles)
    }

    pub fn open_existing_scoped(
        installation_root: &Path,
        scope: InstallerScope,
    ) -> Result<Option<Self>, InstallError> {
        let root = root(installation_root)?;
        let workspace = root.join(scope.workspace());
        match node(&workspace, true) {
            Err(error) if is_missing(&error) => return Ok(None),
            result => result?,
        };
        let owner = read_owner(&workspace)?;
        Self::open_scoped(&root, owner, scope).map(Some)
    }

    /// Opens an installation, or creates its workspace. The id must always be the same.
    ///
    /// The folder itself can be behind a link, but nothing inside it can be one.
    pub fn open(
        installation_root: &Path,
        installation: InstallationId,
    ) -> Result<Self, InstallError> {
        Self::open_scoped(installation_root, installation, InstallerScope::Profiles)
    }

    pub fn open_scoped(
        installation_root: &Path,
        installation: InstallationId,
        scope: InstallerScope,
    ) -> Result<Self, InstallError> {
        let root = root(installation_root)?;
        if root.parent().is_none() {
            return Err(InstallError::UnsafePath(root));
        }
        let workspace = root.join(scope.workspace());
        if !workspace.try_exists()? {
            create_workspace(&root, &workspace, installation)?;
        }
        node(&workspace, true)?;
        if read_owner(&workspace)? != installation {
            return Err(InstallError::Invalid("installation identity differs"));
        }
        let lock_path = workspace.join("lock");
        node(&lock_path, false)?;
        let lock = File::options().read(true).write(true).open(lock_path)?;
        lock_file(&lock)?;
        Ok(Self {
            root,
            workspace,
            installation,
            shared: |_| None,
            known: KnownFiles::default(),
            _lock: lock,
            #[cfg(test)]
            available_override: None,
        })
    }
}

/// Prepares the folder with another name first, so a cut never leaves half of it.
fn create_workspace(
    root: &Path,
    workspace: &Path,
    installation: InstallationId,
) -> Result<(), InstallError> {
    let draft = tempfile::Builder::new()
        .prefix(".moogle-init-")
        .tempdir_in(root)?;
    let mut owner = File::create_new(draft.path().join(OWNER))?;
    owner.write_all(&serde_json::to_vec(&installation)?)?;
    owner.sync_all()?;
    drop(owner);
    File::create_new(draft.path().join("lock"))?.sync_all()?;
    sync_directory(draft.path())?;
    fs::rename(draft.path(), workspace)?;
    sync_directory(root)
}

fn read_owner(workspace: &Path) -> Result<InstallationId, InstallError> {
    let owner = workspace.join(OWNER);
    if node(&owner, false)?.len() > MAX_OWNER_BYTES {
        return Err(InstallError::Invalid("owner marker"));
    }
    Ok(serde_json::from_slice(&read_bounded(
        &owner,
        MAX_OWNER_BYTES,
    )?)?)
}

fn lock_file(lock: &File) -> Result<(), InstallError> {
    let deadline = Instant::now() + LOCK_WAIT;
    loop {
        match lock.try_lock() {
            Ok(()) => return Ok(()),
            Err(fs::TryLockError::WouldBlock) if Instant::now() < deadline => {
                std::thread::sleep(LOCK_RETRY);
            }
            Err(fs::TryLockError::WouldBlock) => return Err(InstallError::Busy),
            Err(fs::TryLockError::Error(error)) => return Err(error.into()),
        }
    }
}
