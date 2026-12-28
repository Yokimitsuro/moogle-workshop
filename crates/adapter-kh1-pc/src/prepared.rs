//! New files that are ready to be installed.

use moogle_domain::{Digest, InstallPath, PatchPlan, TransactionId};
use moogle_formats_pc_package::{Bundle, Index};
use moogle_transaction::{FileInstaller, InstallControl, InstallError, InstallEvent, StagedBuild};
use std::collections::BTreeMap;
use std::fs::File;
use std::path::PathBuf;
use tempfile::TempDir;

use crate::error::{Error, Result};
use crate::progress::Observer;
use crate::{io, lua_backend};

pub(crate) struct PairValidation {
    pub(super) hed: InstallPath,
    pub(super) pkg: InstallPath,
    pub(super) index: Index,
    pub(super) affected: Vec<usize>,
}

/// Dropping it deletes the temporary folder. The installer keeps its own copy of the
/// files before it changes the game.
pub struct PreparedPcHdBuild {
    pub(super) game: &'static str,
    pub(super) _temporary: TempDir,
    pub(super) root: PathBuf,
    pub(super) plan: PatchPlan,
    pub(super) build: StagedBuild,
    pub(super) pairs: Vec<PairValidation>,
    pub(super) executable: PathBuf,
    pub(super) executable_digest: Digest,
    pub(super) lua_review: Option<lua_backend::LoaderState>,
}

pub type PreparedKh1Build = PreparedPcHdBuild;

impl PreparedPcHdBuild {
    pub fn build(&self) -> &StagedBuild {
        &self.build
    }

    /// Installs the prepared files. The game and the store must stay closed, and the
    /// identity of the installation must never change.
    pub fn install(
        &self,
        build_observer: &mut Observer<'_>,
        install_observer: &mut dyn FnMut(InstallEvent) -> InstallControl,
    ) -> Result<TransactionId> {
        if let Some(reviewed) = &self.lua_review
            && !reviewed.revalidate(&self.root, build_observer)?
        {
            return Err(Error::Changed);
        }
        if io::hash(&self.executable, build_observer)? != self.executable_digest {
            return Err(Error::Changed);
        }
        let mut installer = FileInstaller::open(&self.root, self.plan.installation())?;
        installer.set_shared_files(lua_backend::shared_file);
        let id = installer.install(
            &self.plan,
            &self.build,
            |snapshot| {
                self.validate(snapshot, build_observer)
                    .map_err(|e| InstallError::Io(std::io::Error::other(e.to_string())))
            },
            install_observer,
        )?;
        Ok(id)
    }

    /// Accepts the installer-owned snapshot paths, never trusts their contents.
    pub(super) fn validate(
        &self,
        snapshot: &StagedBuild,
        observer: &mut Observer<'_>,
    ) -> Result<()> {
        self.validate_snapshot(snapshot, observer, true)
    }

    pub(super) fn validate_structure(
        &self,
        snapshot: &StagedBuild,
        observer: &mut Observer<'_>,
    ) -> Result<()> {
        self.validate_snapshot(snapshot, observer, false)
    }

    fn validate_snapshot(
        &self,
        snapshot: &StagedBuild,
        observer: &mut Observer<'_>,
        verify_digests: bool,
    ) -> Result<()> {
        if snapshot.plan_id != self.plan.id() || snapshot.changes.len() != self.build.changes.len()
        {
            return Err(Error::Changed);
        }
        let root = io::root(&snapshot.staging_root)?;
        let mut files = BTreeMap::new();
        for expected in &self.build.changes {
            let matching: Vec<_> = snapshot
                .changes
                .iter()
                .filter(|c| c.destination == expected.destination)
                .collect();
            let [actual] = matching.as_slice() else {
                return Err(Error::Changed);
            };
            if actual.new_digest != expected.new_digest
                || actual.original_digest != expected.original_digest
            {
                return Err(Error::Changed);
            }
            let file = io::file(&root, actual.staged_path.as_path())?;
            if verify_digests && io::hash(&file, observer)? != expected.new_digest {
                return Err(Error::Changed);
            }
            files.insert(expected.destination.clone(), file);
        }
        for pair in &self.pairs {
            let pkg_path = &files[&pair.pkg];
            let mut pkg = File::open(pkg_path)?;
            let index = Index::read(&mut File::open(&files[&pair.hed])?, pkg.metadata()?.len())?;
            if index != pair.index {
                return Err(Error::Changed);
            }
            for &position in &pair.affected {
                Bundle::read(&mut pkg, &index.entries()[position])?;
            }
        }
        Ok(())
    }
}

pub(crate) fn relative(path: impl Into<PathBuf>) -> InstallPath {
    InstallPath::new(path).expect("adapter-owned path")
}
