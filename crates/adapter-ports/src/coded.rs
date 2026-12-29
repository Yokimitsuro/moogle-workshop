//! Mods of coded: files that take the place of the ones of the game.

use moogle_adapter_api::{ContentProvider, Observer};
use moogle_domain::{ContentRef, Digest, InstallPath, InstallationId, PatchPlan, TransactionId};
use moogle_product_catalog::{CODED_PORT, PortFile, port_file};
use moogle_transaction::{
    FileInstaller, InstallControl, InstallEvent, SharedFile, StagedBuild, StagedChange,
};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use tempfile::TempDir;

use crate::error::{Error, Result};
use crate::files::{
    check_space, hash, in_parallel, install_path, installed_file, is_missing, node, write_new,
};
use crate::game::fingerprint;
use crate::names::GameNames;

/// An update of the game writes these files again. The new ones stay when the mods are removed.
#[must_use]
pub fn shared_file(_: &str) -> Option<SharedFile> {
    Some(SharedFile::Settings)
}

pub struct CodedAdapter {
    root: PathBuf,
    id: InstallationId,
    fingerprint: String,
}

/// A file of the profile, and the one that the game has in that place.
struct Change<'a> {
    destination: InstallPath,
    content: &'a ContentRef,
    original: Option<Digest>,
}

impl CodedAdapter {
    /// Checks the folder of the game. It does not write anything.
    pub fn open(root: &Path, id: InstallationId, observer: &mut Observer<'_>) -> Result<Self> {
        Ok(Self {
            fingerprint: fingerprint(CODED_PORT, root, observer)?,
            root: root.canonicalize()?,
            id,
        })
    }

    #[must_use]
    pub fn fingerprint(&self) -> &str {
        &self.fingerprint
    }

    /// Fails if the profile has something that the game cannot use.
    pub fn validate_plan(&self, plan: &PatchPlan) -> Result<()> {
        if plan.installation() != self.id {
            return Err(Error::Invalid("plan belongs to a different installation"));
        }
        files_of(plan).map(|_| ())
    }

    /// Copies the files of the mods to a temporary folder inside `parent`.
    pub fn prepare(
        &self,
        plan: &PatchPlan,
        content: &dyn ContentProvider,
        parent: &Path,
        observer: &mut Observer<'_>,
    ) -> Result<PreparedFiles> {
        self.validate_plan(plan)?;
        let parent = parent.canonicalize()?;
        if parent.starts_with(&self.root) || self.root.starts_with(&parent) {
            return Err(Error::Invalid("staging must be outside the installation"));
        }
        let changes = self.changes(plan, observer)?;
        check_space(
            &parent,
            changes.iter().map(|change| change.content.size).sum(),
        )?;
        let temporary = tempfile::Builder::new()
            .prefix("moogle-coded-stage-")
            .tempdir_in(parent)?;
        let numbered = changes.iter().enumerate().collect::<Vec<_>>();
        let staged = in_parallel(
            &numbered,
            "preparing-mods",
            observer,
            |(index, change), observer| {
                let name = format!("{index}.bin");
                write_new(
                    content,
                    change.content,
                    &temporary.path().join(&name),
                    observer,
                )?;
                Ok(StagedChange {
                    destination: change.destination.clone(),
                    staged_path: InstallPath::new(name)
                        .map_err(|_| Error::Invalid("staged path"))?,
                    new_digest: change.content.digest,
                    original_digest: change.original,
                })
            },
        )?;
        Ok(PreparedFiles {
            build: StagedBuild {
                plan_id: plan.id(),
                staging_root: temporary.path().to_owned(),
                changes: staged,
            },
            _temporary: temporary,
            root: self.root.clone(),
            plan: plan.clone(),
        })
    }

    /// The files that are different from the ones of the game.
    fn changes<'a>(
        &self,
        plan: &'a PatchPlan,
        observer: &mut Observer<'_>,
    ) -> Result<Vec<Change<'a>>> {
        let mut files = files_of(plan)?;
        let mut names = GameNames::new(&self.root);
        for (path, _) in &mut files {
            *path = names.find(path)?;
        }
        let changes = in_parallel(&files, "checking", observer, |(path, content), observer| {
            let file = self.root.join(path.as_path());
            match node(&file, false) {
                Ok(_) => Ok(Change {
                    destination: self.name_in_game(&file)?,
                    content,
                    original: Some(hash(&file, observer)?),
                }),
                Err(error) if is_missing(&error) => Ok(Change {
                    destination: path.clone(),
                    content,
                    original: None,
                }),
                Err(error) => Err(error),
            }
        })?;
        Ok(changes
            .into_iter()
            .filter(|change| change.original != Some(change.content.digest))
            .collect())
    }

    /// The same path with the capital letters that the game uses, so the names never change.
    fn name_in_game(&self, file: &Path) -> Result<InstallPath> {
        let file = file.canonicalize()?;
        file.strip_prefix(&self.root)
            .ok()
            .and_then(|path| InstallPath::new(path).ok())
            .ok_or(Error::Invalid("a file is outside the installation"))
    }
}

/// If two mods have the same file, the one that goes last in the plan wins.
fn files_of(plan: &PatchPlan) -> Result<Vec<(InstallPath, &ContentRef)>> {
    let mut files = BTreeMap::new();
    for operation in plan.operations() {
        let (path, content) = installed_file(operation)?;
        if port_file(CODED_PORT, path) != PortFile::Install {
            return Err(Error::Unsupported(path.to_owned()));
        }
        let (path, key) = install_path(path)?;
        files.insert(key, (path, content));
    }
    Ok(files.into_values().collect())
}

/// The files of a profile, ready to be installed.
pub struct PreparedFiles {
    /// It is deleted when this is dropped.
    _temporary: TempDir,
    root: PathBuf,
    plan: PatchPlan,
    build: StagedBuild,
}

impl PreparedFiles {
    #[must_use]
    pub const fn build(&self) -> &StagedBuild {
        &self.build
    }

    /// Puts all the files in the game, or none of them.
    pub fn install(
        &self,
        observer: &mut dyn FnMut(InstallEvent) -> InstallControl,
    ) -> Result<TransactionId> {
        let mut installer = FileInstaller::open(&self.root, self.plan.installation())?;
        installer.set_shared_files(shared_file);
        // The installer checks every file before and after it copies it.
        Ok(installer.install(&self.plan, &self.build, |_| Ok(()), observer)?)
    }
}
