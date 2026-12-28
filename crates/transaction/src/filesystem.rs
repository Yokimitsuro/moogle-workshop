//! Local replacement/addition engine with adapter-supplied snapshot validation.
use crate::filesystem_io::*;
use crate::{
    Digest, InstallationId, JournalEntry, PatchPlan, StagedBuild, StagedBuildError, TransactionId,
    TransactionJournal, TransactionState,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tempfile::NamedTempFile;
use thiserror::Error;

/// Status checks hold the installation lock for a few milliseconds, so opening
/// waits this long before it reports the installation as busy.
const LOCK_WAIT: Duration = Duration::from_secs(2);
const LOCK_RETRY: Duration = Duration::from_millis(20);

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallControl {
    Continue,
    Cancel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallerScope {
    Profiles,
    ExternalTools,
    ExternalAssets,
}

impl InstallerScope {
    fn workspace(self) -> &'static str {
        match self {
            Self::Profiles => WORKSPACE,
            Self::ExternalTools => TOOLS_WORKSPACE,
            Self::ExternalAssets => ASSETS_WORKSPACE,
        }
    }
}

/// Byte progress is per file. State events follow a persisted state boundary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InstallEvent {
    State(TransactionState),
    Bytes {
        phase: &'static str,
        entry: usize,
        completed: u64,
        total: u64,
    },
    BeforeReplace(usize),
    AfterReplace(usize),
    BeforeRestore(usize),
    AfterRestore(usize),
}

#[derive(Debug, Error)]
pub enum InstallError {
    #[error("installation I/O failed: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid recovery journal: {0}")]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    Build(#[from] StagedBuildError),
    #[error("unsafe or unsupported installation path: {0}")]
    UnsafePath(PathBuf),
    #[error("file is missing, modified, or failed verification: {0}")]
    Changed(PathBuf),
    #[error("another installer is using this installation")]
    Busy,
    #[error("restore or recover transaction {0} before applying another profile")]
    Pending(TransactionId),
    #[error("installation operation cancelled safely")]
    Cancelled,
    #[error("installation resource limit exceeded")]
    Limit,
    #[error("insufficient disk space: need {required} bytes, available {available}")]
    Space { required: u64, available: u64 },
    #[error("invalid transaction: {0}")]
    Invalid(&'static str),
    #[error("transaction {id} needs recovery: {cause}; rollback failed: {recovery}")]
    RecoveryRequired {
        id: TransactionId,
        cause: String,
        recovery: String,
    },
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    root: PathBuf,
    journal: TransactionJournal,
    /// Write-ahead intent for absent parents of Add operations. No recursive deletion.
    #[serde(default)]
    created_directories: Vec<crate::InstallPath>,
}

/// A destination that other programs may also manage, such as the settings of a
/// loader. Every other destination keeps the strict rule: an unknown version
/// stops the restoration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SharedFile {
    /// A version written by another program is kept as it is.
    Settings,
    /// Like `Settings`. In addition, a file that this transaction added stays
    /// once another program has written any shared file, because that program
    /// now relies on it.
    Runtime,
}

/// Classifies an installation-relative path written with forward slashes.
pub type SharedFiles = fn(&str) -> Option<SharedFile>;

/// One destination of a committed transaction, compared with the disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InspectedFile {
    pub destination: crate::InstallPath,
    pub original_digest: Option<Digest>,
    /// Restoring leaves the current file alone: it belongs to another program.
    pub kept: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Inspection {
    pub files: Vec<InspectedFile>,
    /// Every destination still holds exactly what the transaction installed.
    pub intact: bool,
}

/// Holds an OS lock until dropped. Application/game files must not be modified
/// by another program during a transaction. See the documented threat model.
pub struct FileInstaller {
    root: PathBuf,
    workspace: PathBuf,
    installation: InstallationId,
    shared: SharedFiles,
    _lock: File,
    #[cfg(test)]
    available_override: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RollbackAction {
    Done,
    RemoveAdded,
    RestoreReplacement,
    ResumeReplacement,
    FinishReplacement,
    RestoreMissing,
    KeepExternal,
}

impl FileInstaller {
    const DISCARD_PREFIX: &'static str = ".discard-";

    /// Opens recovery metadata only when it already exists. Does not create or
    /// alter files. The persisted owner is the stable identity across restarts.
    pub fn open_existing(installation_root: &Path) -> Result<Option<Self>, InstallError> {
        Self::open_existing_scoped(installation_root, InstallerScope::Profiles)
    }

    pub fn open_existing_scoped(
        installation_root: &Path,
        scope: InstallerScope,
    ) -> Result<Option<Self>, InstallError> {
        let root = root(installation_root)?;
        let workspace = root.join(scope.workspace());
        match fs::symlink_metadata(&workspace) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error.into()),
            Ok(_) => (),
        }
        node(&workspace, true)?;
        let marker = workspace.join("owner.json");
        node(&marker, false)?;
        let owner = serde_json::from_slice(&read_bounded(&marker, 128)?)?;
        Self::open_scoped(&root, owner, scope).map(Some)
    }

    pub fn installation_id(&self) -> InstallationId {
        self.installation
    }

    /// Declares the destinations that other programs may also manage.
    /// Without a declaration no destination is shared.
    pub fn set_shared_files(&mut self, shared: SharedFiles) {
        self.shared = shared;
    }

    fn shared_file(&self, entry: &JournalEntry) -> Option<SharedFile> {
        let path = entry.destination.as_path().to_str()?.replace('\\', "/");
        (self.shared)(&path)
    }

    /// Whether another program has written this destination, given its current
    /// digest. A file that is missing or holds the original needs no exception.
    fn written_by_another_program(&self, entry: &JournalEntry, current: Option<Digest>) -> bool {
        current.is_some_and(|current| {
            current != entry.new_digest && Some(current) != entry.original_digest
        }) && self.shared_file(entry).is_some()
    }

    /// Checks a restored destination. Another program may write a shared file
    /// right after its original is back; its version stays.
    fn expect_restored(
        &self,
        entry: &JournalEntry,
        target: &Path,
        observer: &mut Observer<'_>,
        index: usize,
    ) -> Result<(), InstallError> {
        let current = match hash_phase(target, observer, "restoring", index) {
            // Its length changed while it was being read.
            Err(InstallError::Changed(_)) if self.shared_file(entry).is_some() => return Ok(()),
            result => result?,
        };
        if current != entry.original_digest && !self.written_by_another_program(entry, current) {
            return Err(InstallError::Changed(target.to_owned()));
        }
        Ok(())
    }

    /// Whether an intact destination stays because another program relies on it.
    fn relied_on_by_another_program(&self, entry: &JournalEntry, current: Option<Digest>) -> bool {
        entry.original_digest.is_none()
            && current == Some(entry.new_digest)
            && self.shared_file(entry) == Some(SharedFile::Runtime)
    }

    /// Opens an existing installation, not a drive root. Ancestors of the
    /// selected root are resolved once; links below that boundary are rejected.
    /// The ID must be stable across application restarts.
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
        let marker = workspace.join("owner.json");
        if !workspace.try_exists()? {
            // Publish initialization as a directory, never a half-written marker.
            let bootstrap = tempfile::Builder::new()
                .prefix(".moogle-init-")
                .tempdir_in(&root)?;
            let mut file = File::create_new(bootstrap.path().join("owner.json"))?;
            file.write_all(&serde_json::to_vec(&installation)?)?;
            file.sync_all()?;
            drop(file);
            File::create_new(bootstrap.path().join("lock"))?.sync_all()?;
            sync_directory(bootstrap.path())?;
            fs::rename(bootstrap.path(), &workspace)?;
            sync_directory(&root)?;
        }
        node(&workspace, true)?;
        if node(&marker, false)?.len() > 128 {
            return Err(InstallError::Invalid("owner marker"));
        }
        let owner: InstallationId = serde_json::from_slice(&read_bounded(&marker, 128)?)?;
        if owner != installation {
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
            _lock: lock,
            #[cfg(test)]
            available_override: None,
        })
    }

    /// Moves one fully validated journal between installer-owned scopes on the
    /// same installation. Both scopes stay locked for the atomic directory
    /// rename, and the persisted installation identity is unchanged.
    pub fn transfer_transaction_to(
        &mut self,
        id: TransactionId,
        destination: &mut Self,
    ) -> Result<(), InstallError> {
        if self.root != destination.root
            || self.installation != destination.installation
            || self.workspace == destination.workspace
        {
            return Err(InstallError::Invalid("transaction scope differs"));
        }
        let record = self.load(id)?;
        if record.journal.state() != TransactionState::Committed {
            return Err(InstallError::Invalid("uncommitted transaction transfer"));
        }
        if destination.directory(id).try_exists()? {
            return Err(InstallError::Invalid(
                "transaction already exists in destination scope",
            ));
        }
        if let Some(pending) = destination
            .transactions()?
            .iter()
            .find(|journal| journal.state() != TransactionState::RolledBack)
        {
            return Err(InstallError::Pending(pending.id));
        }
        fs::rename(self.directory(id), destination.directory(id))?;
        sync_directory(&self.workspace)?;
        sync_directory(&destination.workspace)?;
        Ok(())
    }

    /// Includes committed and interrupted records. Corrupt records block writes.
    pub fn transactions(&self) -> Result<Vec<TransactionJournal>, InstallError> {
        node(&self.workspace, true)?;
        let mut records = Vec::new();
        for (count, entry) in fs::read_dir(&self.workspace)?.enumerate() {
            if count > MAX_ENTRIES {
                return Err(InstallError::Limit);
            }
            let entry = entry?;
            let name = entry.file_name();
            let name = name
                .to_str()
                .ok_or(InstallError::Invalid("transaction directory name"))?;
            if matches!(name, "owner.json" | "lock")
                || name.starts_with(".prepare-")
                || Self::discarded_id(name).is_some()
            {
                continue;
            }
            let id = name
                .parse::<TransactionId>()
                .map_err(|_| InstallError::Invalid("transaction directory name"))?;
            if name != id.to_string() {
                return Err(InstallError::Invalid("noncanonical transaction ID"));
            }
            records.push(self.load(id)?.journal);
        }
        records.sort_by_key(|journal| journal.id);
        Ok(records)
    }

    /// Snapshots adapter output, invokes structural validation on that snapshot,
    /// backs up originals, and applies replacements. Ordinary errors/cancellation
    /// roll back automatically. Panics/process termination require recover().
    pub fn install(
        &mut self,
        plan: &PatchPlan,
        build: &StagedBuild,
        validate: impl FnOnce(&StagedBuild) -> Result<(), InstallError>,
        observer: &mut Observer<'_>,
    ) -> Result<TransactionId, InstallError> {
        build.validate_for(plan)?;
        if plan.installation() != self.installation {
            return Err(InstallError::Invalid("plan installation differs"));
        }
        if build.changes.is_empty() || build.changes.len() > MAX_ENTRIES {
            return Err(InstallError::Limit);
        }
        // Completed rollback payloads can be many GiB. Reclaim them before
        // calculating free space for a new snapshot.
        self.prune_rolled_back()?;
        if let Some(pending) = self
            .transactions()?
            .iter()
            .find(|j| j.state() != TransactionState::RolledBack)
        {
            return Err(InstallError::Pending(pending.id));
        }
        let staging = root(&build.staging_root)?;
        if staging.starts_with(&self.root) || self.root.starts_with(&staging) {
            return Err(InstallError::Invalid(
                "adapter staging must be separate from the installation",
            ));
        }
        let mut keys = BTreeSet::new();
        let mut created_directories = Vec::new();
        let mut directory_keys = BTreeSet::new();
        let mut required = MAX_JOURNAL;
        let mut largest = 0;
        for change in &build.changes {
            if !keys.insert(portable(&change.destination)?) {
                return Err(InstallError::Invalid("aliased destinations"));
            }
            let (target, missing) = destination_at(
                &self.root,
                &change.destination,
                change.original_digest.is_none(),
            )?;
            for parent in missing {
                if directory_keys.insert(portable(&parent)?) {
                    created_directories.push(parent);
                }
            }
            if target.try_exists()? && node(&target, false)?.permissions().readonly() {
                return Err(InstallError::Invalid("read-only destination"));
            }
            let source = file_at(&staging, &change.staged_path)?;
            if node(&source, false)?.permissions().readonly() {
                return Err(InstallError::Invalid("read-only staged output"));
            }
            let new = node(&source, false)?.len();
            let old = if change.original_digest.is_some() {
                node(&target, false)?.len()
            } else {
                0
            };
            required = required
                .checked_add(new)
                .and_then(|v| v.checked_add(old))
                .ok_or(InstallError::Limit)?;
            largest = largest.max(new).max(old);
        }
        if created_directories.len() > MAX_ENTRIES {
            return Err(InstallError::Limit);
        }
        if !directory_keys.is_disjoint(&keys) {
            return Err(InstallError::Invalid("file/directory destination alias"));
        }
        self.check_space(required.checked_add(largest).ok_or(InstallError::Limit)?)?;
        let mut record = Record {
            root: self.root.clone(),
            journal: TransactionJournal::new(self.installation, plan.id()),
            created_directories,
        };
        for (i, change) in build.changes.iter().enumerate() {
            record.journal.entries.push(JournalEntry {
                destination: change.destination.clone(),
                staged_path: relative(format!("staged/{i}.bin")),
                backup_path: change
                    .original_digest
                    .map(|_| relative(format!("backups/{i}.bin"))),
                original_digest: change.original_digest,
                new_digest: change.new_digest,
            });
        }
        let bootstrap = tempfile::Builder::new()
            .prefix(".prepare-")
            .tempdir_in(&self.workspace)?;
        fs::create_dir(bootstrap.path().join("staged"))?;
        fs::create_dir(bootstrap.path().join("backups"))?;
        fs::create_dir(bootstrap.path().join("working"))?;
        write_record(bootstrap.path(), &record)?;
        fs::rename(bootstrap.path(), self.directory(record.journal.id))?;
        sync_directory(&self.workspace)?;
        let id = record.journal.id;
        let result = self.apply(&mut record, build, &staging, validate, observer);
        match result {
            Ok(()) => Ok(id),
            Err(cause) => {
                // Reload persisted state, never trust an in-memory transition whose save failed.
                match self.rollback(id, &mut |event| {
                    observer(event);
                    InstallControl::Continue
                }) {
                    Ok(()) => Err(cause),
                    Err(recovery) => Err(InstallError::RecoveryRequired {
                        id,
                        cause: cause.to_string(),
                        recovery: recovery.to_string(),
                    }),
                }
            }
        }
    }

    fn apply(
        &self,
        record: &mut Record,
        build: &StagedBuild,
        staging: &Path,
        validate: impl FnOnce(&StagedBuild) -> Result<(), InstallError>,
        observer: &mut Observer<'_>,
    ) -> Result<(), InstallError> {
        emit(observer, InstallEvent::State(TransactionState::Planned))?;
        let directory = self.directory(record.journal.id);
        let mut snapshot = build.clone();
        snapshot.staging_root = directory.clone();
        for (i, entry) in record.journal.entries.iter().enumerate() {
            let source = file_at(staging, &build.changes[i].staged_path)?;
            let target = file_at(&directory, &entry.staged_path)?;
            let temporary = copy_verified(
                &source,
                target.parent().unwrap(),
                entry.new_digest,
                observer,
                "staging",
                i,
            )?;
            publish(temporary, &target, false)?;
            snapshot.changes[i].staged_path = entry.staged_path.clone();
        }
        self.transition(record, TransactionState::Staged, observer)?;
        validate(&snapshot)?;
        // Validator success never substitutes for content verification.
        for (i, entry) in record.journal.entries.iter().enumerate() {
            expect_hash(
                &file_at(&directory, &entry.staged_path)?,
                Some(entry.new_digest),
                observer,
                i,
            )?;
        }
        self.transition(record, TransactionState::Validated, observer)?;
        for (i, entry) in record.journal.entries.iter().enumerate() {
            let (target, _) = destination_at(
                &self.root,
                &entry.destination,
                entry.original_digest.is_none(),
            )?;
            if let (Some(path), Some(digest)) = (&entry.backup_path, entry.original_digest) {
                let backup = file_at(&directory, path)?;
                let temporary = copy_verified(
                    &target,
                    backup.parent().unwrap(),
                    digest,
                    observer,
                    "backup",
                    i,
                )?;
                publish(temporary, &backup, false)?;
            }
        }
        self.transition(record, TransactionState::BackedUp, observer)?;
        self.transition(record, TransactionState::Committing, observer)?;
        // Intent is durable before a directory or game file is created. All
        // publication still happens under the same lock and rollback journal.
        for parent in &record.created_directories {
            let target = file_at(&self.root, parent)?;
            fs::create_dir(&target)?;
            sync_directory(target.parent().unwrap())?;
        }
        for (i, entry) in record.journal.entries.iter().enumerate() {
            emit(observer, InstallEvent::BeforeReplace(i))?;
            let target = file_at(&self.root, &entry.destination)?;
            expect_hash(&target, entry.original_digest, observer, i)?;
            let source = file_at(&directory, &entry.staged_path)?;
            self.check_space(
                node(&source, false)?
                    .len()
                    .checked_add(MAX_JOURNAL)
                    .ok_or(InstallError::Limit)?,
            )?;
            let temporary = copy_verified(
                &source,
                &directory.join("working"),
                entry.new_digest,
                observer,
                "installing",
                i,
            )?;
            if let Some(path) = &entry.backup_path {
                let backup = file_at(&directory, path)?;
                expect_hash(&backup, entry.original_digest, observer, i)?;
                temporary
                    .as_file()
                    .set_permissions(node(&backup, false)?.permissions())?;
                temporary.as_file().sync_all()?;
            }
            // Check again after a potentially long copy, immediately before publication.
            expect_hash(
                &file_at(&self.root, &entry.destination)?,
                entry.original_digest,
                observer,
                i,
            )?;
            publish(temporary, &target, entry.original_digest.is_some())?;
            emit(observer, InstallEvent::AfterReplace(i))?;
            expect_hash(&target, Some(entry.new_digest), observer, i)?;
        }
        for (i, entry) in record.journal.entries.iter().enumerate() {
            expect_hash(
                &file_at(&self.root, &entry.destination)?,
                Some(entry.new_digest),
                observer,
                i,
            )?;
        }
        for entry in &record.journal.entries {
            fs::remove_file(file_at(&directory, &entry.staged_path)?)?;
        }
        sync_directory(&directory.join("staged"))?;
        // No cancellation after the committed record is durable.
        record
            .journal
            .transition(TransactionState::Committed)
            .map_err(|_| InstallError::Invalid("state transition"))?;
        write_record(&directory, record)?;
        observer(InstallEvent::State(TransactionState::Committed));
        Ok(())
    }

    /// Records the application's verified selection only after a successful commit.
    /// Missing keys (including old journals) never count as an unchanged selection.
    pub fn remember_selection(
        &mut self,
        id: TransactionId,
        key: crate::Digest,
    ) -> Result<(), InstallError> {
        let mut record = self.load(id)?;
        if record.journal.state() != TransactionState::Committed {
            return Err(InstallError::Invalid(
                "selection requires a committed transaction",
            ));
        }
        record.journal.selection_key = Some(key);
        write_record(&self.directory(id), &record)
    }

    /// Read-only verification before reusing an already installed selection.
    pub fn verify_committed(
        &self,
        id: TransactionId,
        observer: &mut Observer<'_>,
    ) -> Result<(), InstallError> {
        let record = self.load(id)?;
        if record.journal.state() != TransactionState::Committed {
            return Err(InstallError::Invalid("transaction is not committed"));
        }
        for (index, entry) in record.journal.entries.iter().enumerate() {
            expect_hash(
                &file_at(&self.root, &entry.destination)?,
                Some(entry.new_digest),
                observer,
                index,
            )?;
        }
        Ok(())
    }

    /// Read-only check before reusing or replacing a committed transaction.
    /// Shared files may have changed; any other change is an error.
    pub fn inspect_committed(
        &self,
        id: TransactionId,
        observer: &mut Observer<'_>,
    ) -> Result<Inspection, InstallError> {
        let record = self.load(id)?;
        if record.journal.state() != TransactionState::Committed {
            return Err(InstallError::Invalid("transaction is not committed"));
        }
        let mut digests = Vec::with_capacity(record.journal.entries.len());
        for (index, entry) in record.journal.entries.iter().enumerate() {
            let target = destination_at(&self.root, &entry.destination, true)?.0;
            let current = hash(&target, observer, index)?;
            if current != Some(entry.new_digest) && self.shared_file(entry).is_none() {
                return Err(InstallError::Changed(target));
            }
            digests.push(current);
        }
        let entries = &record.journal.entries;
        let taken_over = entries
            .iter()
            .zip(&digests)
            .any(|(entry, current)| self.written_by_another_program(entry, *current));
        Ok(Inspection {
            intact: entries
                .iter()
                .zip(&digests)
                .all(|(entry, current)| *current == Some(entry.new_digest)),
            files: entries
                .iter()
                .zip(&digests)
                .map(|(entry, current)| InspectedFile {
                    destination: entry.destination.clone(),
                    original_digest: entry.original_digest,
                    kept: self.written_by_another_program(entry, *current)
                        || (taken_over && self.relied_on_by_another_program(entry, *current)),
                })
                .collect(),
        })
    }

    /// Returns an upper bound for the byte count read by [`Self::verify_committed`]
    /// and [`Self::inspect_committed`]. A missing file counts as empty.
    /// This is a read-only estimate for a global progress indicator.
    pub fn estimated_verify_work(&self, id: TransactionId) -> Result<(usize, u64), InstallError> {
        let record = self.load(id)?;
        if record.journal.state() != TransactionState::Committed {
            return Err(InstallError::Invalid("transaction is not committed"));
        }
        let mut total = 0_u64;
        for entry in &record.journal.entries {
            let target = destination_at(&self.root, &entry.destination, true)?.0;
            let length = match node(&target, false) {
                Ok(metadata) => metadata.len(),
                Err(InstallError::Io(error)) if error.kind() == std::io::ErrorKind::NotFound => 0,
                Err(error) => return Err(error),
            };
            total = total.checked_add(length).ok_or(InstallError::Limit)?;
        }
        Ok((record.journal.entries.len(), total))
    }

    /// Returns an upper-bound byte count for a rollback progress indicator.
    /// The estimate includes cancellable preflight, the final overwrite guard,
    /// atomic-swap verification, and interrupted-swap recovery. It never changes state.
    pub fn estimated_rollback_work(&self, id: TransactionId) -> Result<(usize, u64), InstallError> {
        let record = self.load(id)?;
        if !matches!(
            record.journal.state(),
            TransactionState::Committing
                | TransactionState::Committed
                | TransactionState::RollingBack
        ) {
            return Ok((record.journal.entries.len(), 0));
        }
        let directory = self.directory(id);
        let mut total = 0_u64;
        for (index, entry) in record.journal.entries.iter().enumerate() {
            let (target, _) = destination_at(&self.root, &entry.destination, true)?;
            let current = match node(&target, false) {
                Ok(metadata) => metadata.len(),
                Err(InstallError::Io(error)) if error.kind() == std::io::ErrorKind::NotFound => 0,
                Err(error) => return Err(error),
            };
            let backup = match entry.backup_path.as_ref() {
                Some(path) => match node(&file_at(&directory, path)?, false) {
                    Ok(metadata) => metadata.len(),
                    Err(InstallError::Io(error))
                        if error.kind() == std::io::ErrorKind::NotFound =>
                    {
                        0
                    }
                    Err(error) => return Err(error),
                },
                None => 0,
            };
            let working = match node(
                &directory.join(format!("working/restore-{index}.bin")),
                false,
            ) {
                Ok(metadata) => metadata.len(),
                Err(InstallError::Io(error)) if error.kind() == std::io::ErrorKind::NotFound => 0,
                Err(error) => return Err(error),
            };
            total = total
                .checked_add(current.checked_mul(2).ok_or(InstallError::Limit)?)
                .and_then(|value| {
                    backup
                        .checked_mul(2)
                        .and_then(|part| value.checked_add(part))
                })
                .and_then(|value| {
                    working
                        .checked_mul(2)
                        .and_then(|part| value.checked_add(part))
                })
                .ok_or(InstallError::Limit)?;
        }
        Ok((record.journal.entries.len(), total))
    }

    /// Restores only known installed hashes. Unknown external edits stop recovery.
    /// A file that is no longer there cannot be overwritten, so its verified
    /// original is put back, together with any parent directory it needs.
    /// Files declared with [`Self::set_shared_files`] are the exception: a
    /// version written by another program stays.
    /// A committed snapshot has a cancellable read-only preflight. Cancellation
    /// is ignored after `RollingBack` is durable so restoration cannot stop halfway.
    pub fn rollback(
        &mut self,
        id: TransactionId,
        observer: &mut Observer<'_>,
    ) -> Result<(), InstallError> {
        let mut record = self.load(id)?;
        let state = record.journal.state();
        if state == TransactionState::RolledBack {
            return Ok(());
        }
        let directory = self.directory(id);
        if matches!(
            state,
            TransactionState::Committing
                | TransactionState::Committed
                | TransactionState::RollingBack
        ) {
            let cancellable_preflight = state == TransactionState::Committed;
            let actions = {
                let mut preflight = |event| {
                    let control = observer(event);
                    if cancellable_preflight {
                        control
                    } else {
                        InstallControl::Continue
                    }
                };
                let mut actions = Vec::with_capacity(record.journal.entries.len());
                let mut relied_on = Vec::new();
                // Validate every current file and recovery source before
                // changing state or restoring any destination.
                for (i, entry) in record.journal.entries.iter().enumerate() {
                    let target = destination_at(&self.root, &entry.destination, true)?.0;
                    let current = hash(&target, &mut preflight, i)?;
                    let working = directory.join(format!("working/restore-{i}.bin"));
                    let held = hash(&working, &mut preflight, i)?;
                    if self.relied_on_by_another_program(entry, current) {
                        relied_on.push(i);
                    }
                    let action = match entry.original_digest {
                        _ if self.written_by_another_program(entry, current) => {
                            if held.is_some_and(|held| held != entry.new_digest) {
                                return Err(InstallError::Changed(working));
                            }
                            RollbackAction::KeepExternal
                        }
                        None => match (current, held) {
                            (Some(current), None) if current == entry.new_digest => {
                                RollbackAction::RemoveAdded
                            }
                            (None, None) => RollbackAction::Done,
                            _ => return Err(InstallError::Changed(target)),
                        },
                        Some(original) if current == Some(original) => match held {
                            None => RollbackAction::Done,
                            Some(held) if held == entry.new_digest => {
                                let backup = entry
                                    .backup_path
                                    .as_ref()
                                    .ok_or(InstallError::Invalid("replacement backup mapping"))?;
                                if hash(&file_at(&directory, backup)?, &mut preflight, i)?.is_some()
                                {
                                    return Err(InstallError::Changed(working));
                                }
                                RollbackAction::FinishReplacement
                            }
                            _ => return Err(InstallError::Changed(working)),
                        },
                        Some(original) if current == Some(entry.new_digest) => {
                            if held.is_some() {
                                return Err(InstallError::Changed(working));
                            }
                            let backup = entry
                                .backup_path
                                .as_ref()
                                .ok_or(InstallError::Invalid("replacement backup mapping"))?;
                            expect_hash(
                                &file_at(&directory, backup)?,
                                Some(original),
                                &mut preflight,
                                i,
                            )?;
                            RollbackAction::RestoreReplacement
                        }
                        Some(original) if current.is_none() => {
                            if held.is_some_and(|held| held != entry.new_digest) {
                                return Err(InstallError::Changed(working));
                            }
                            let backup = entry
                                .backup_path
                                .as_ref()
                                .ok_or(InstallError::Invalid("replacement backup mapping"))?;
                            expect_hash(
                                &file_at(&directory, backup)?,
                                Some(original),
                                &mut preflight,
                                i,
                            )?;
                            if held.is_some() {
                                RollbackAction::ResumeReplacement
                            } else {
                                RollbackAction::RestoreMissing
                            }
                        }
                        _ => return Err(InstallError::Changed(target)),
                    };
                    actions.push(action);
                }
                if actions.contains(&RollbackAction::KeepExternal) {
                    for i in relied_on {
                        actions[i] = RollbackAction::KeepExternal;
                    }
                }
                // Catch cancellation requested after the last streamed block but
                // before the point where rollback becomes non-cancellable.
                emit(
                    &mut preflight,
                    InstallEvent::Bytes {
                        phase: "restore-ready",
                        entry: 0,
                        completed: 0,
                        total: 0,
                    },
                )?;
                actions
            };
            let mut never_cancel = |event| {
                observer(event);
                InstallControl::Continue
            };
            if state != TransactionState::RollingBack {
                self.transition(
                    &mut record,
                    TransactionState::RollingBack,
                    &mut never_cancel,
                )?;
            }
            for (i, entry) in record.journal.entries.iter().enumerate().rev() {
                never_cancel(InstallEvent::BeforeRestore(i));
                let (target, missing) = destination_at(&self.root, &entry.destination, true)?;
                let working = directory.join(format!("working/restore-{i}.bin"));
                if matches!(
                    actions[i],
                    RollbackAction::ResumeReplacement | RollbackAction::RestoreMissing
                ) {
                    for parent in &missing {
                        let parent = self.root.join(parent.as_path());
                        fs::create_dir(&parent)?;
                        sync_directory(parent.parent().unwrap())?;
                    }
                }
                match actions[i] {
                    RollbackAction::Done => {}
                    RollbackAction::KeepExternal => {
                        // An interrupted swap may have left our own displaced
                        // file behind. Only those exact bytes are discarded.
                        if working.try_exists()? {
                            expect_hash_phase(
                                &working,
                                Some(entry.new_digest),
                                &mut never_cancel,
                                "restoring",
                                i,
                            )?;
                            fs::remove_file(&working)?;
                            sync_directory(working.parent().unwrap())?;
                        }
                    }
                    RollbackAction::RemoveAdded => {
                        // Only the exact file introduced by this transaction is removed.
                        expect_hash_phase(
                            &target,
                            Some(entry.new_digest),
                            &mut never_cancel,
                            "restoring",
                            i,
                        )?;
                        fs::remove_file(&target)?;
                        sync_directory(target.parent().unwrap())?;
                    }
                    RollbackAction::RestoreReplacement => {
                        let backup = file_at(
                            &directory,
                            entry
                                .backup_path
                                .as_ref()
                                .ok_or(InstallError::Invalid("replacement backup mapping"))?,
                        )?;
                        // A second current-target check closes the cancellable
                        // preflight race. Both renames remain on the installation
                        // volume, so no multi-GiB restoration copy is required.
                        expect_hash_phase(
                            &target,
                            Some(entry.new_digest),
                            &mut never_cancel,
                            "restoring",
                            i,
                        )?;
                        fs::rename(&target, &working)?;
                        sync_directory(target.parent().unwrap())?;
                        sync_directory(working.parent().unwrap())?;
                        fs::rename(&backup, &target)?;
                        sync_directory(backup.parent().unwrap())?;
                        sync_directory(target.parent().unwrap())?;
                        if let Err(cause) =
                            self.expect_restored(entry, &target, &mut never_cancel, i)
                        {
                            let recovery = (|| -> Result<(), InstallError> {
                                fs::rename(&target, &backup)?;
                                fs::rename(&working, &target)?;
                                sync_directory(backup.parent().unwrap())?;
                                sync_directory(target.parent().unwrap())?;
                                Ok(())
                            })();
                            return match recovery {
                                Ok(()) => Err(cause),
                                Err(recovery) => Err(InstallError::RecoveryRequired {
                                    id,
                                    cause: cause.to_string(),
                                    recovery: recovery.to_string(),
                                }),
                            };
                        }
                        fs::remove_file(&working)?;
                        sync_directory(working.parent().unwrap())?;
                    }
                    RollbackAction::ResumeReplacement => {
                        let backup = file_at(
                            &directory,
                            entry
                                .backup_path
                                .as_ref()
                                .ok_or(InstallError::Invalid("replacement backup mapping"))?,
                        )?;
                        // Verify the displaced installed file so it remains a
                        // trustworthy fallback until publication succeeds.
                        expect_hash_phase(
                            &working,
                            Some(entry.new_digest),
                            &mut never_cancel,
                            "restoring",
                            i,
                        )?;
                        fs::rename(&backup, &target)?;
                        sync_directory(backup.parent().unwrap())?;
                        sync_directory(target.parent().unwrap())?;
                        if let Err(cause) =
                            self.expect_restored(entry, &target, &mut never_cancel, i)
                        {
                            let recovery = (|| -> Result<(), InstallError> {
                                fs::rename(&target, &backup)?;
                                fs::rename(&working, &target)?;
                                sync_directory(backup.parent().unwrap())?;
                                sync_directory(target.parent().unwrap())?;
                                Ok(())
                            })();
                            return match recovery {
                                Ok(()) => Err(cause),
                                Err(recovery) => Err(InstallError::RecoveryRequired {
                                    id,
                                    cause: cause.to_string(),
                                    recovery: recovery.to_string(),
                                }),
                            };
                        }
                        fs::remove_file(&working)?;
                        sync_directory(working.parent().unwrap())?;
                    }
                    RollbackAction::RestoreMissing => {
                        let backup = file_at(
                            &directory,
                            entry
                                .backup_path
                                .as_ref()
                                .ok_or(InstallError::Invalid("replacement backup mapping"))?,
                        )?;
                        // The target must still be absent: a rename would
                        // replace a file that appeared after the preflight.
                        expect_hash_phase(&target, None, &mut never_cancel, "restoring", i)?;
                        fs::rename(&backup, &target)?;
                        sync_directory(backup.parent().unwrap())?;
                        sync_directory(target.parent().unwrap())?;
                        if let Err(cause) =
                            self.expect_restored(entry, &target, &mut never_cancel, i)
                        {
                            fs::rename(&target, &backup)?;
                            sync_directory(backup.parent().unwrap())?;
                            sync_directory(target.parent().unwrap())?;
                            return Err(cause);
                        }
                    }
                    RollbackAction::FinishReplacement => {
                        // Publication was already verified before the process
                        // stopped. Revalidate both sides before discarding the
                        // displaced installed bytes.
                        self.expect_restored(entry, &target, &mut never_cancel, i)?;
                        expect_hash_phase(
                            &working,
                            Some(entry.new_digest),
                            &mut never_cancel,
                            "restoring",
                            i,
                        )?;
                        fs::remove_file(&working)?;
                        sync_directory(working.parent().unwrap())?;
                    }
                }
                never_cancel(InstallEvent::AfterRestore(i));
                if matches!(
                    actions[i],
                    RollbackAction::Done | RollbackAction::RemoveAdded
                ) {
                    self.expect_restored(entry, &target, &mut never_cancel, i)?;
                }
            }
            for parent in record.created_directories.iter().rev() {
                let target = self.root.join(parent.as_path());
                match root(&target) {
                    Ok(_) => {
                        // Preserve anything added by another program. Never recurse.
                        match fs::remove_dir(&target) {
                            Ok(()) => sync_directory(target.parent().unwrap())?,
                            Err(e) if e.kind() == std::io::ErrorKind::DirectoryNotEmpty => (),
                            Err(e) => return Err(e.into()),
                        }
                    }
                    Err(InstallError::Io(e)) if e.kind() == std::io::ErrorKind::NotFound => (),
                    Err(e) => return Err(e),
                }
            }
        }
        // Pre-commit states have never changed a game file.
        record
            .journal
            .transition(TransactionState::RolledBack)
            .map_err(|_| InstallError::Invalid("rollback transition"))?;
        write_record(&directory, &record)?;
        observer(InstallEvent::State(TransactionState::RolledBack));
        Ok(())
    }

    /// Startup recovery rolls back incomplete work, but preserves committed mods.
    pub fn recover(&mut self, observer: &mut Observer<'_>) -> Result<(), InstallError> {
        for journal in self.transactions()? {
            if !matches!(
                journal.state(),
                TransactionState::Committed | TransactionState::RolledBack
            ) {
                self.rollback(journal.id, observer)?;
            }
        }
        Ok(())
    }

    /// Atomically retires recovery payloads whose rollback has completed.
    ///
    /// The transaction directory is first renamed to an ignored tombstone, so
    /// a process interruption during deletion can never turn safe cleanup into
    /// a malformed active journal. Tombstones are retried on the next call.
    pub fn prune_rolled_back(&mut self) -> Result<usize, InstallError> {
        self.prune_discarded()?;
        let rolled_back = self
            .transactions()?
            .into_iter()
            .filter(|journal| journal.state() == TransactionState::RolledBack)
            .map(|journal| journal.id)
            .collect::<Vec<_>>();
        for id in &rolled_back {
            let source = self.directory(*id);
            let discarded = self
                .workspace
                .join(format!("{}{}", Self::DISCARD_PREFIX, id));
            if discarded.try_exists()? {
                return Err(InstallError::Invalid("duplicate discarded transaction"));
            }
            fs::rename(source, &discarded)?;
            sync_directory(&self.workspace)?;
            remove_discarded_transaction(&discarded)?;
            sync_directory(&self.workspace)?;
        }
        Ok(rolled_back.len())
    }

    fn discarded_id(name: &str) -> Option<TransactionId> {
        let value = name.strip_prefix(Self::DISCARD_PREFIX)?;
        let id = value.parse::<TransactionId>().ok()?;
        (value == id.to_string()).then_some(id)
    }

    fn prune_discarded(&self) -> Result<(), InstallError> {
        node(&self.workspace, true)?;
        let mut discarded = Vec::new();
        for (count, entry) in fs::read_dir(&self.workspace)?.enumerate() {
            if count >= MAX_ENTRIES {
                return Err(InstallError::Limit);
            }
            let entry = entry?;
            let name = entry
                .file_name()
                .into_string()
                .map_err(|_| InstallError::Invalid("transaction directory name"))?;
            if Self::discarded_id(&name).is_some() {
                discarded.push(entry.path());
            }
        }
        for directory in discarded {
            remove_discarded_transaction(&directory)?;
            sync_directory(&self.workspace)?;
        }
        Ok(())
    }

    fn directory(&self, id: TransactionId) -> PathBuf {
        self.workspace.join(id.to_string())
    }

    fn transition(
        &self,
        record: &mut Record,
        state: TransactionState,
        observer: &mut Observer<'_>,
    ) -> Result<(), InstallError> {
        record
            .journal
            .transition(state)
            .map_err(|_| InstallError::Invalid("state transition"))?;
        write_record(&self.directory(record.journal.id), record)?;
        emit(observer, InstallEvent::State(state))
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

    fn load(&self, id: TransactionId) -> Result<Record, InstallError> {
        // Revalidate the root and intermediate directory on every recovery load.
        if root(&self.root)? != self.root {
            return Err(InstallError::Invalid("installation root changed"));
        }
        node(&self.workspace, true)?;
        let directory = self.directory(id);
        node(&directory, true)?;
        let record: Record =
            serde_json::from_slice(&read_bounded(&directory.join("journal.json"), MAX_JOURNAL)?)?;
        let journal = &record.journal;
        if record.root != self.root
            || journal.installation != self.installation
            || journal.id != id
            || journal.schema_version != 1
        {
            return Err(InstallError::Invalid("journal identity or schema"));
        }
        if journal.entries.is_empty() || journal.entries.len() > MAX_ENTRIES {
            return Err(InstallError::Limit);
        }
        let mut keys = BTreeSet::new();
        for (i, entry) in journal.entries.iter().enumerate() {
            if !keys.insert(portable(&entry.destination)?)
                || entry.staged_path != relative(format!("staged/{i}.bin"))
                || entry.backup_path
                    != entry
                        .original_digest
                        .map(|_| relative(format!("backups/{i}.bin")))
            {
                return Err(InstallError::Invalid("journal entry mapping"));
            }
        }
        if record.created_directories.len() > MAX_ENTRIES {
            return Err(InstallError::Limit);
        }
        let mut parents = BTreeSet::new();
        for parent in &record.created_directories {
            let key = portable(parent)?;
            if !parents.insert(key.clone())
                || keys.contains(&key)
                || !journal.entries.iter().any(|entry| {
                    entry.original_digest.is_none()
                        && entry.destination.as_path().starts_with(parent.as_path())
                })
                || journal.entries.iter().any(|entry| {
                    entry.original_digest.is_some()
                        && entry.destination.as_path().starts_with(parent.as_path())
                })
            {
                return Err(InstallError::Invalid("journal directory mapping"));
            }
        }
        Ok(record)
    }
}

/// Removes only the flat, installer-owned transaction layout. Links,
/// unexpected names, nested directories and excessive entries fail closed.
fn remove_discarded_transaction(directory: &Path) -> Result<(), InstallError> {
    match node(directory, true) {
        Ok(_) => (),
        Err(InstallError::Io(error)) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(());
        }
        Err(error) => return Err(error),
    }
    let mut children = Vec::new();
    for (count, entry) in fs::read_dir(directory)?.enumerate() {
        if count >= 4 {
            return Err(InstallError::Limit);
        }
        let entry = entry?;
        let name = entry
            .file_name()
            .into_string()
            .map_err(|_| InstallError::Invalid("discarded transaction entry"))?;
        if name != "journal.json" && !matches!(name.as_str(), "staged" | "backups" | "working") {
            return Err(InstallError::Invalid("discarded transaction entry"));
        }
        children.push((name, entry.path()));
    }
    for (name, path) in children {
        if name == "journal.json" {
            node(&path, false)?;
            fs::remove_file(path)?;
        } else {
            remove_flat_directory(&path)?;
        }
    }
    fs::remove_dir(directory)?;
    Ok(())
}

fn remove_flat_directory(directory: &Path) -> Result<(), InstallError> {
    match node(directory, true) {
        Ok(_) => (),
        Err(InstallError::Io(error)) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(());
        }
        Err(error) => return Err(error),
    }
    let mut files = Vec::new();
    for (count, entry) in fs::read_dir(directory)?.enumerate() {
        if count >= MAX_ENTRIES {
            return Err(InstallError::Limit);
        }
        let entry = entry?;
        node(&entry.path(), false)?;
        files.push(entry.path());
    }
    for file in files {
        fs::remove_file(file)?;
    }
    fs::remove_dir(directory)?;
    Ok(())
}

fn relative(value: String) -> crate::InstallPath {
    crate::InstallPath::new(value).expect("generated relative path")
}

fn read_bounded(path: &Path, limit: u64) -> Result<Vec<u8>, InstallError> {
    if node(path, false)?.len() > limit {
        return Err(InstallError::Limit);
    }
    let mut bytes = Vec::new();
    File::open(path)?.take(limit + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err(InstallError::Limit);
    }
    Ok(bytes)
}

fn write_record(directory: &Path, record: &Record) -> Result<(), InstallError> {
    node(directory, true)?;
    let path = directory.join("journal.json");
    if path.try_exists()? {
        node(&path, false)?;
    }
    let bytes = serde_json::to_vec(record)?;
    if bytes.len() as u64 > MAX_JOURNAL {
        return Err(InstallError::Limit);
    }
    let mut temporary = NamedTempFile::new_in(directory)?;
    temporary.write_all(&bytes)?;
    temporary.as_file().sync_all()?;
    publish(temporary, &path, true)
}

#[cfg(test)]
#[path = "filesystem_tests.rs"]
mod tests;
