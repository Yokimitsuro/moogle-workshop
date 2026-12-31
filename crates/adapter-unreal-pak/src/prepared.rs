//! The files of a profile, ready to be installed.

use moogle_adapter_api::Observer;
use moogle_domain::{Digest, PatchPlan, TransactionId};
use moogle_transaction::{FileInstaller, InstallControl, InstallError, InstallEvent, StagedBuild};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use tempfile::TempDir;

use crate::error::{Error, Result};
use crate::games::shared_file;
use crate::io::{check, hash};

/// The program of the game, as it was when the adapter was opened.
#[derive(Clone)]
pub(crate) struct Executable {
    pub(crate) path: PathBuf,
    pub(crate) digest: Digest,
}

impl Executable {
    pub(crate) fn check(&self, observer: &mut Observer<'_>) -> Result<()> {
        if hash(&self.path, "checking-executable", observer)? != self.digest {
            return Err(Error::Changed);
        }
        Ok(())
    }
}

pub struct PreparedUnrealPakBuild {
    /// It is deleted when this is dropped.
    pub(crate) _temporary: TempDir,
    pub(crate) root: PathBuf,
    pub(crate) plan: PatchPlan,
    pub(crate) build: StagedBuild,
    pub(crate) executable: Executable,
}

impl PreparedUnrealPakBuild {
    #[must_use]
    pub const fn build(&self) -> &StagedBuild {
        &self.build
    }

    /// Puts all the files in the game, or none of them.
    pub fn install(
        &self,
        build_observer: &mut Observer<'_>,
        install_observer: &mut dyn FnMut(InstallEvent) -> InstallControl,
    ) -> Result<TransactionId> {
        self.executable.check(build_observer)?;
        let mut installer = FileInstaller::open(&self.root, self.plan.installation())?;
        installer.set_shared_files(shared_file);
        Ok(installer.install(
            &self.plan,
            &self.build,
            |snapshot| {
                self.validate(snapshot, build_observer)
                    .map_err(|error| InstallError::Io(std::io::Error::other(error.to_string())))
            },
            install_observer,
        )?)
    }

    /// The files are still the ones that were prepared.
    pub(crate) fn validate(
        &self,
        snapshot: &StagedBuild,
        observer: &mut Observer<'_>,
    ) -> Result<()> {
        let changes = &snapshot.changes;
        let is_same = snapshot.plan_id == self.plan.id()
            && changes.len() == self.build.changes.len()
            && files(snapshot) == files(&self.build);
        if !is_same {
            return Err(Error::Changed);
        }
        let total = changes.len() as u64;
        for (done, change) in (1..).zip(changes) {
            let path = snapshot.staging_root.join(change.staged_path.as_path());
            if hash(&path, "verifying-staged-paks", observer)? != change.new_digest {
                return Err(Error::Changed);
            }
            check(observer, "verifying-staged-paks", done, total)?;
        }
        Ok(())
    }
}

/// Each file with its new contents and the ones that it had.
fn files(build: &StagedBuild) -> BTreeSet<(&Path, Digest, Option<Digest>)> {
    let changes = build.changes.iter();
    let files = changes.map(|change| {
        let destination = change.destination.as_path();
        (destination, change.new_digest, change.original_digest)
    });
    files.collect()
}
