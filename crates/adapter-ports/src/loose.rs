//! Files that take the place of the ones of the game: the mods of coded and of Melody of Memory, and
//! the videos of the collections.

use moogle_adapter_api::{BuildEvent, ContentProvider, GameNames, Observer, in_parallel};
use moogle_domain::{ContentRef, Digest, InstallPath, InstallationId, PatchPlan, TransactionId};
use moogle_transaction::{
    FileInstaller, InstallControl, InstallEvent, InstallerScope, SharedFile, StagedBuild,
    StagedChange,
};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use tempfile::TempDir;

use crate::error::{Error, Result};
use crate::files::{check_space, hash, install_path, installed_file, is_missing, node, write_new};
use crate::game::{fingerprint, is_mod_file};

/// With fewer files they are probably large, so they go one by one.
const MANY: usize = 32;

/// An update of the game writes these files again. The new ones stay when the mods are removed.
#[must_use]
pub fn shared_file(_: &str) -> Option<SharedFile> {
    Some(SharedFile::Settings)
}

pub struct LooseFilesAdapter {
    game: String,
    root: PathBuf,
    id: InstallationId,
    fingerprint: String,
}

impl LooseFilesAdapter {
    /// Checks the folder of the game. It does not write anything.
    pub fn open(
        game: &str,
        root: &Path,
        id: InstallationId,
        observer: &mut Observer<'_>,
    ) -> Result<Self> {
        Ok(Self {
            game: game.to_owned(),
            fingerprint: fingerprint(game, root, observer)?,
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
        files_of(&self.game, plan).map(|_| ())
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
        let mut files = LooseFiles::find(&self.root, files_of(&self.game, plan)?, observer)?;
        files.leave_out_equal();
        files.prepare(
            InstallerScope::Profiles,
            plan.clone(),
            content,
            parent,
            observer,
        )
    }
}

/// A file of the profile, and the one that the game has in that place.
struct Change<'a> {
    destination: InstallPath,
    content: &'a ContentRef,
    original: Option<Digest>,
}

impl Change<'_> {
    fn is_already_there(&self) -> bool {
        self.original == Some(self.content.digest)
    }

    /// What has to be copied.
    fn size(&self) -> u64 {
        if self.is_already_there() {
            0
        } else {
            self.content.size
        }
    }
}

/// Runs `work` with each file. If they are few, the progress is in bytes, from their `size`.
fn each<T: Sync, R: Send>(
    files: &[T],
    size: impl Fn(&T) -> u64,
    phase: &'static str,
    observer: &mut Observer<'_>,
    work: impl Fn(&T, &mut Observer<'_>) -> Result<R> + Sync,
) -> Result<Vec<R>> {
    if files.len() >= MANY {
        return Ok(in_parallel(files, phase, observer, work)?);
    }
    let total = files.iter().map(&size).sum();
    let mut done = 0;
    let files = files.iter().map(|file| {
        let result = work(file, &mut |event| {
            let completed = done + event.completed;
            observer(BuildEvent {
                phase,
                completed,
                total,
            })
        })?;
        done += size(file);
        Ok(result)
    });
    files.collect()
}

/// Files with their places in the game.
pub struct LooseFiles<'a> {
    root: PathBuf,
    changes: Vec<Change<'a>>,
}

impl<'a> LooseFiles<'a> {
    /// Looks at the files that the game has in those places. It does not write anything.
    pub fn find(
        root: &Path,
        mut files: Vec<(InstallPath, &'a ContentRef)>,
        observer: &mut Observer<'_>,
    ) -> Result<Self> {
        let root = root.canonicalize()?;
        let mut names = GameNames::new(&root);
        for (path, _) in &mut files {
            *path = names.find(path)?;
        }
        let size = |(path, _): &(InstallPath, _)| {
            fs::metadata(root.join(path.as_path())).map_or(0, |file| file.len())
        };
        let changes = each(
            &files,
            size,
            "checking",
            observer,
            |(path, content), observer| {
                let file = root.join(path.as_path());
                match node(&file, false) {
                    Ok(_) => Ok(Change {
                        destination: name_in_game(&root, &file)?,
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
            },
        )?;
        Ok(Self { root, changes })
    }

    /// Forgets the files that the game already has.
    fn leave_out_equal(&mut self) {
        self.changes.retain(|change| !change.is_already_there());
    }

    /// Copies the files of the mods that the game does not have to a temporary folder inside
    /// `parent`.
    pub fn prepare(
        &self,
        scope: InstallerScope,
        plan: PatchPlan,
        content: &dyn ContentProvider,
        parent: &Path,
        observer: &mut Observer<'_>,
    ) -> Result<PreparedFiles> {
        let Self { root, changes } = self;
        let parent = parent.canonicalize()?;
        if parent.starts_with(root) || root.starts_with(&parent) {
            return Err(Error::Invalid("staging must be outside the installation"));
        }
        check_space(&parent, changes.iter().map(Change::size).sum())?;
        let temporary = tempfile::Builder::new()
            .prefix("moogle-files-stage-")
            .tempdir_in(parent)?;
        let numbered = changes.iter().enumerate().collect::<Vec<_>>();
        let staged = each(
            &numbered,
            |(_, change)| change.size(),
            "preparing-mods",
            observer,
            |(index, change), observer| {
                let name = format!("{index}.bin");
                if !change.is_already_there() {
                    let file = temporary.path().join(&name);
                    write_new(content, change.content, &file, observer)?;
                }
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
            root: root.clone(),
            scope,
            plan,
        })
    }
}

/// The same path with the capital letters that the game uses, so the names never change.
fn name_in_game(root: &Path, file: &Path) -> Result<InstallPath> {
    let file = file.canonicalize()?;
    file.strip_prefix(root)
        .ok()
        .and_then(|path| InstallPath::new(path).ok())
        .ok_or(Error::Invalid("a file is outside the installation"))
}

/// If two mods have the same file, the one that goes last in the plan wins.
fn files_of<'a>(game: &str, plan: &'a PatchPlan) -> Result<Vec<(InstallPath, &'a ContentRef)>> {
    let mut files = BTreeMap::new();
    for operation in plan.operations() {
        let (path, content) = installed_file(operation)?;
        if !is_mod_file(game, path) {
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
    scope: InstallerScope,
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
        let installation = self.plan.installation();
        let mut installer = FileInstaller::open_scoped(&self.root, installation, self.scope)?;
        installer.set_shared_files(shared_file);
        // The installer checks every file before and after it copies it.
        Ok(installer.install(&self.plan, &self.build, |_| Ok(()), observer)?)
    }
}
