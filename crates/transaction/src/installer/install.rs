//! Puts new files in the game.

use crate::disk::{
    MAX_ENTRIES, Observer, copy_verified, create_directory, destination_at, emit, expect_hash,
    file_at, node, portable, publish, root, sync_directory,
};
use crate::installer::record::{MAX_JOURNAL, Record, backup_path, staged_path, write_record};
use crate::installer::{FileInstaller, InstallControl, InstallError, InstallEvent};
use crate::{JournalEntry, StagedBuild, TransactionJournal, TransactionState};
use moogle_domain::{InstallPath, PatchPlan, TransactionId};
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

impl FileInstaller {
    /// Copies the new files to the workspace, checks them with `validate`, keeps a copy of the
    /// original ones and replaces them.
    ///
    /// If something fails or it is cancelled, the game goes back to how it was. If the program
    /// is closed halfway, [`Self::recover`] does it.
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
        // The old copies can be very large, so they go before looking at the free space.
        self.prune_rolled_back()?;
        self.expect_nothing_installed()?;
        let staging = root(&build.staging_root)?;
        if staging.starts_with(&self.root) || self.root.starts_with(&staging) {
            return Err(InstallError::Invalid(
                "adapter staging must be separate from the installation",
            ));
        }
        let created_directories = self.check_changes(build, &staging)?;
        let mut record = self.new_record(plan, build, created_directories);
        self.create_transaction(&record)?;
        let id = record.journal.id;
        let Err(cause) = self.apply(&mut record, build, &staging, validate, observer) else {
            return Ok(id);
        };
        // This uses the state on disk, because saving the last one could be what failed.
        let undone = self.rollback(id, &mut |event| {
            observer(event);
            InstallControl::Continue
        });
        Err(match undone {
            Ok(()) => cause,
            Err(recovery) => InstallError::recovery_required(id, &cause, &recovery),
        })
    }

    /// Checks everything that can be known before writing. Returns the folders to create.
    fn check_changes(
        &self,
        build: &StagedBuild,
        staging: &Path,
    ) -> Result<Vec<InstallPath>, InstallError> {
        let mut files = BTreeSet::new();
        let mut directories = BTreeSet::new();
        let mut created_directories = Vec::new();
        let mut required = MAX_JOURNAL;
        let mut largest = 0;
        for change in &build.changes {
            if !files.insert(portable(&change.destination)?) {
                return Err(InstallError::Invalid("aliased destinations"));
            }
            let is_new = change.original_digest.is_none();
            let (target, missing) = destination_at(&self.root, &change.destination, is_new)?;
            for parent in missing {
                if directories.insert(portable(&parent)?) {
                    created_directories.push(parent);
                }
            }
            if target.try_exists()? && node(&target, false)?.permissions().readonly() {
                return Err(InstallError::Invalid("read-only destination"));
            }
            let source = node(&file_at(staging, &change.staged_path)?, false)?;
            if source.permissions().readonly() {
                return Err(InstallError::Invalid("read-only staged output"));
            }
            let old_length = if is_new {
                0
            } else {
                node(&target, false)?.len()
            };
            for length in [source.len(), old_length] {
                required = required.checked_add(length).ok_or(InstallError::Limit)?;
                largest = largest.max(length);
            }
        }
        if created_directories.len() > MAX_ENTRIES {
            return Err(InstallError::Limit);
        }
        if !directories.is_disjoint(&files) {
            return Err(InstallError::Invalid("file/directory destination alias"));
        }
        self.check_space(required.checked_add(largest).ok_or(InstallError::Limit)?)?;
        Ok(created_directories)
    }

    fn new_record(
        &self,
        plan: &PatchPlan,
        build: &StagedBuild,
        created_directories: Vec<InstallPath>,
    ) -> Record {
        let mut journal = TransactionJournal::new(self.installation, plan.id());
        let entries = build.changes.iter().enumerate();
        journal.entries = entries
            .map(|(index, change)| JournalEntry {
                destination: change.destination.clone(),
                staged_path: staged_path(index),
                backup_path: change.original_digest.map(|_| backup_path(index)),
                original_digest: change.original_digest,
                new_digest: change.new_digest,
            })
            .collect();
        Record {
            root: self.root.clone(),
            journal,
            created_directories,
        }
    }

    /// The folder gets its final name once everything is inside.
    fn create_transaction(&self, record: &Record) -> Result<(), InstallError> {
        let draft = tempfile::Builder::new()
            .prefix(".prepare-")
            .tempdir_in(&self.workspace)?;
        for name in ["staged", "backups", "working"] {
            fs::create_dir(draft.path().join(name))?;
        }
        write_record(draft.path(), record)?;
        fs::rename(draft.path(), self.directory(record.journal.id))?;
        sync_directory(&self.workspace)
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
        let snapshot = stage(record, build, staging, &directory, observer)?;
        self.transition(record, TransactionState::Staged, observer)?;
        validate(&snapshot)?;
        // The adapter had the files, so they are checked again.
        for (index, entry) in record.journal.entries.iter().enumerate() {
            let staged = file_at(&directory, &entry.staged_path)?;
            expect_hash(&staged, Some(entry.new_digest), observer, index)?;
        }
        self.transition(record, TransactionState::Validated, observer)?;
        self.back_up(record, &directory, observer)?;
        self.transition(record, TransactionState::BackedUp, observer)?;
        self.transition(record, TransactionState::Committing, observer)?;
        for parent in &record.created_directories {
            create_directory(&file_at(&self.root, parent)?)?;
        }
        for (index, entry) in record.journal.entries.iter().enumerate() {
            self.replace(&directory, index, entry, observer)?;
        }
        self.expect_installed(record, observer)?;
        for entry in &record.journal.entries {
            fs::remove_file(file_at(&directory, &entry.staged_path)?)?;
        }
        sync_directory(&directory.join("staged"))?;
        // Once this is saved, it cannot be cancelled any more.
        self.save_state(record, TransactionState::Committed)?;
        observer(InstallEvent::State(TransactionState::Committed));
        Ok(())
    }

    fn back_up(
        &self,
        record: &Record,
        directory: &Path,
        observer: &mut Observer<'_>,
    ) -> Result<(), InstallError> {
        for (index, entry) in record.journal.entries.iter().enumerate() {
            let is_new = entry.original_digest.is_none();
            let (target, _) = destination_at(&self.root, &entry.destination, is_new)?;
            if let (Some(path), Some(original)) = (&entry.backup_path, entry.original_digest) {
                let backup = file_at(directory, path)?;
                let backups = directory.join("backups");
                let copy = copy_verified(&target, &backups, original, observer, "backup", index)?;
                publish(copy, &backup, false)?;
            }
        }
        Ok(())
    }

    fn replace(
        &self,
        directory: &Path,
        index: usize,
        entry: &JournalEntry,
        observer: &mut Observer<'_>,
    ) -> Result<(), InstallError> {
        emit(observer, InstallEvent::BeforeReplace(index))?;
        let target = file_at(&self.root, &entry.destination)?;
        expect_hash(&target, entry.original_digest, observer, index)?;
        let staged = file_at(directory, &entry.staged_path)?;
        let length = node(&staged, false)?.len();
        self.check_space(length.checked_add(MAX_JOURNAL).ok_or(InstallError::Limit)?)?;
        let working = directory.join("working");
        let digest = entry.new_digest;
        let copy = copy_verified(&staged, &working, digest, observer, "installing", index)?;
        if let Some(path) = &entry.backup_path {
            let backup = file_at(directory, path)?;
            expect_hash(&backup, entry.original_digest, observer, index)?;
            let permissions = node(&backup, false)?.permissions();
            copy.as_file().set_permissions(permissions)?;
            copy.as_file().sync_all()?;
        }
        // A large copy takes a while, so the original is checked again.
        let target = file_at(&self.root, &entry.destination)?;
        expect_hash(&target, entry.original_digest, observer, index)?;
        publish(copy, &target, entry.original_digest.is_some())?;
        emit(observer, InstallEvent::AfterReplace(index))?;
        expect_hash(&target, Some(digest), observer, index)
    }
}

/// Copies the prepared files to the workspace. Returns where they are now.
fn stage(
    record: &Record,
    build: &StagedBuild,
    staging: &Path,
    directory: &Path,
    observer: &mut Observer<'_>,
) -> Result<StagedBuild, InstallError> {
    let mut snapshot = build.clone();
    snapshot.staging_root = directory.to_owned();
    for (index, entry) in record.journal.entries.iter().enumerate() {
        let source = file_at(staging, &build.changes[index].staged_path)?;
        let target = file_at(directory, &entry.staged_path)?;
        let staged = directory.join("staged");
        let digest = entry.new_digest;
        let copy = copy_verified(&source, &staged, digest, observer, "staging", index)?;
        publish(copy, &target, false)?;
        snapshot.changes[index].staged_path = entry.staged_path.clone();
    }
    Ok(snapshot)
}
