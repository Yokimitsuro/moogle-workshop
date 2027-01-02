//! Puts new files in the game.

use crate::disk::{
    MAX_ENTRIES, Observer, copy_verified, create_directory, destination_at, each, emit, file_at,
    move_file, move_new_file, node, portable, publish, root, sync_directory,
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
            Ok(()) => {
                // The copies can be very large. If they cannot go now, they go the next time.
                let _ = self.prune_rolled_back();
                cause
            }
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
            if change.is_already_there(staging) {
                continue;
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
            }
        }
        if created_directories.len() > MAX_ENTRIES {
            return Err(InstallError::Limit);
        }
        if !directories.is_disjoint(&files) {
            return Err(InstallError::Invalid("file/directory destination alias"));
        }
        self.check_space(required)?;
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
        each(
            &record.journal.entries,
            observer,
            |index, entry, observer| {
                if is_already_there(entry, &directory) {
                    return Ok(());
                }
                let staged = file_at(&directory, &entry.staged_path)?;
                let digest = Some(entry.new_digest);
                self.known.expect_hash(&staged, digest, observer, index)
            },
        )?;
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
        let entries = record.journal.entries.iter();
        let digests = entries.flat_map(|entry| [Some(entry.new_digest), entry.original_digest]);
        let digests = digests.flatten().collect::<Vec<_>>();
        record.journal.known_files = self.known.with_digests(&digests);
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
        each(
            &record.journal.entries,
            observer,
            |index, entry, observer| {
                let is_new = entry.original_digest.is_none();
                let (target, _) = destination_at(&self.root, &entry.destination, is_new)?;
                if let (Some(path), Some(original)) = (&entry.backup_path, entry.original_digest) {
                    let backup = file_at(directory, path)?;
                    // With a second name the original is kept without a copy. The new file does
                    // not change it, because it takes its place instead of writing in it.
                    if fs::hard_link(&target, &backup).is_err() {
                        let backups = directory.join("backups");
                        let copy =
                            copy_verified(&target, &backups, original, observer, "backup", index)?;
                        publish(copy, &backup, false)?;
                    }
                    let (known, original) = (&self.known, Some(original));
                    known.expect_hash_phase(&backup, original, observer, "backup", index)?;
                }
                Ok(())
            },
        )
        .map(|_| ())
    }

    /// The new file is already in the same disk, so it only has to be moved.
    fn replace(
        &self,
        directory: &Path,
        index: usize,
        entry: &JournalEntry,
        observer: &mut Observer<'_>,
    ) -> Result<(), InstallError> {
        emit(observer, InstallEvent::BeforeReplace(index))?;
        if is_already_there(entry, directory) {
            return emit(observer, InstallEvent::AfterReplace(index));
        }
        let staged = file_at(directory, &entry.staged_path)?;
        if let Some(path) = &entry.backup_path {
            let backup = node(&file_at(directory, path)?, false)?;
            fs::set_permissions(&staged, backup.permissions())?;
        }
        // Another program could have changed the original meanwhile.
        let target = file_at(&self.root, &entry.destination)?;
        let original = entry.original_digest;
        self.known.expect_hash(&target, original, observer, index)?;
        if entry.original_digest.is_some() {
            move_file(&staged, &target)?;
        } else {
            move_new_file(&staged, &target)?;
        }
        emit(observer, InstallEvent::AfterReplace(index))
    }
}

/// The game already had the file of the mod, so nothing was prepared for it.
fn is_already_there(entry: &JournalEntry, directory: &Path) -> bool {
    entry.original_digest == Some(entry.new_digest)
        && !directory.join(entry.staged_path.as_path()).exists()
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
    let entries = &record.journal.entries;
    each(entries, observer, |index, entry, observer| {
        if build.changes[index].is_already_there(staging) {
            return Ok(());
        }
        let source = file_at(staging, &build.changes[index].staged_path)?;
        let target = file_at(directory, &entry.staged_path)?;
        let staged = directory.join("staged");
        let digest = entry.new_digest;
        let copy = copy_verified(&source, &staged, digest, observer, "staging", index)?;
        publish(copy, &target, false)
    })?;
    for (change, entry) in snapshot.changes.iter_mut().zip(entries) {
        change.staged_path = entry.staged_path.clone();
    }
    Ok(snapshot)
}
