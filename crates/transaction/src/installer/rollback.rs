//! Puts the original files back.
//!
//! First it looks at every file and decides what to do with it. If any of them is not as
//! expected, nothing is touched. Then it restores them, from the last one to the first.

use crate::disk::{
    KnownFiles, Observer, create_directory, destination_at, each, emit, file_at, is_missing,
    move_file, remove_file, root, sync_directory,
};
use crate::installer::record::Record;
use crate::installer::{FileInstaller, InstallControl, InstallError, InstallEvent};
use crate::{JournalEntry, TransactionState};
use moogle_domain::{Digest, InstallPath, TransactionId};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

/// What to do with a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Action {
    /// The original is already there.
    Nothing,
    /// The game did not have it.
    RemoveAdded,
    /// Change the installed file for the original.
    Restore,
    /// The same, after a cut: the installed file was already set aside.
    ResumeRestore,
    /// The original is back, but the installed file is still aside.
    FinishRestore,
    /// Somebody removed the installed file.
    RestoreMissing,
    /// Another program wrote it, so it stays.
    KeepExternal,
}

/// A file of the game and its copies.
struct Place<'a> {
    index: usize,
    entry: &'a JournalEntry,
    directory: &'a Path,
    target: PathBuf,
    /// Folders of the file that are not there any more.
    missing: Vec<InstallPath>,
    /// Where the installed file waits until the original is back.
    aside: PathBuf,
    known: &'a KnownFiles,
}

/// Where the installed file waits until the original is back.
pub(super) fn aside_path(directory: &Path, index: usize) -> PathBuf {
    directory.join(format!("working/restore-{index}.bin"))
}

impl Place<'_> {
    fn backup(&self) -> Result<PathBuf, InstallError> {
        let path = self.entry.backup_path.as_ref();
        let path = path.ok_or(InstallError::Invalid("replacement backup mapping"))?;
        file_at(self.directory, path)
    }

    /// Only the file that was installed can be moved or removed.
    fn expect_installed(
        &self,
        path: &Path,
        observer: &mut Observer<'_>,
    ) -> Result<(), InstallError> {
        let installed = Some(self.entry.new_digest);
        let (known, index) = (self.known, self.index);
        known.expect_hash_phase(path, installed, observer, "restoring", index)
    }
}

impl FileInstaller {
    /// Puts the original files back. It stops if another program changed any of them, unless it
    /// is one of [`Self::set_shared_files`], which stays as it is. If a file is not there any
    /// more, its original comes back, with its folders.
    ///
    /// It can be cancelled while the files are checked, but not once it starts to restore.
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
        if state.may_change_files() {
            let can_cancel = state == TransactionState::Committed;
            let actions = self.choose_actions(&record, &mut |event| match observer(event) {
                control if can_cancel => control,
                _ => InstallControl::Continue,
            })?;
            let observer: &mut Observer<'_> = &mut |event| {
                observer(event);
                InstallControl::Continue
            };
            if state != TransactionState::RollingBack {
                self.transition(&mut record, TransactionState::RollingBack, observer)?;
            }
            self.restore_files(&record, &actions, observer)?;
            self.remove_created_directories(&record)?;
        }
        self.save_state(&mut record, TransactionState::RolledBack)?;
        observer(InstallEvent::State(TransactionState::RolledBack));
        Ok(())
    }

    fn place<'a>(
        &'a self,
        directory: &'a Path,
        index: usize,
        entry: &'a JournalEntry,
    ) -> Result<Place<'a>, InstallError> {
        let (target, missing) = destination_at(&self.root, &entry.destination, true)?;
        Ok(Place {
            index,
            entry,
            directory,
            target,
            missing,
            aside: aside_path(directory, index),
            known: &self.known,
        })
    }

    /// Looks at every file without changing anything.
    fn choose_actions(
        &self,
        record: &Record,
        observer: &mut Observer<'_>,
    ) -> Result<Vec<Action>, InstallError> {
        let directory = self.directory(record.journal.id);
        let entries = &record.journal.entries;
        let chosen = each(entries, observer, |index, entry, observer| {
            let place = self.place(&directory, index, entry)?;
            let current = self.known.hash(&place.target, observer, index)?;
            let is_relied_on = self.relied_on_by_another_program(entry, current);
            let action = self.choose_action(&place, current, observer)?;
            Ok((action, is_relied_on))
        })?;
        let is_taken_over = chosen
            .iter()
            .any(|(action, _)| *action == Action::KeepExternal);
        let actions = chosen.into_iter().map(|(action, is_relied_on)| {
            if is_taken_over && is_relied_on {
                Action::KeepExternal
            } else {
                action
            }
        });
        let actions = actions.collect();
        // The last chance to cancel.
        emit(
            observer,
            InstallEvent::Bytes {
                phase: "restore-ready",
                entry: 0,
                completed: 0,
                total: 0,
            },
        )?;
        Ok(actions)
    }

    fn choose_action(
        &self,
        place: &Place<'_>,
        current: Option<Digest>,
        observer: &mut Observer<'_>,
    ) -> Result<Action, InstallError> {
        let Place {
            index,
            entry,
            known,
            ..
        } = *place;
        let installed = entry.new_digest;
        let aside = known.hash(&place.aside, observer, index)?;
        let has_installed_aside = aside == Some(installed);
        let bad_target = || Err(InstallError::Changed(place.target.clone()));
        let bad_aside = || Err(InstallError::Changed(place.aside.clone()));

        if self.written_by_another_program(entry, current) {
            return if aside.is_none() || has_installed_aside {
                Ok(Action::KeepExternal)
            } else {
                bad_aside()
            };
        }
        let Some(original) = entry.original_digest else {
            return match (current, aside) {
                (None, None) => Ok(Action::Nothing),
                (Some(current), None) if current == installed => Ok(Action::RemoveAdded),
                _ => bad_target(),
            };
        };
        if current == Some(original) {
            return if aside.is_none() {
                Ok(Action::Nothing)
            } else if has_installed_aside
                && known.hash(&place.backup()?, observer, index)?.is_none()
            {
                Ok(Action::FinishRestore)
            } else {
                bad_aside()
            };
        }
        let action = match current {
            Some(current) if current != installed => return bad_target(),
            Some(_) if aside.is_none() => Action::Restore,
            None if aside.is_none() => Action::RestoreMissing,
            None if has_installed_aside => Action::ResumeRestore,
            _ => return bad_aside(),
        };
        known.expect_hash(&place.backup()?, Some(original), observer, index)?;
        Ok(action)
    }

    fn restore_files(
        &self,
        record: &Record,
        actions: &[Action],
        observer: &mut Observer<'_>,
    ) -> Result<(), InstallError> {
        let id = record.journal.id;
        let directory = self.directory(id);
        for (index, entry) in record.journal.entries.iter().enumerate().rev() {
            observer(InstallEvent::BeforeRestore(index));
            let place = self.place(&directory, index, entry)?;
            match actions[index] {
                Action::Nothing => {}
                Action::KeepExternal => {
                    // A cut could have left the installed file aside.
                    if place.aside.try_exists()? {
                        place.expect_installed(&place.aside, observer)?;
                        remove_file(&place.aside)?;
                    }
                }
                Action::RemoveAdded => {
                    place.expect_installed(&place.target, observer)?;
                    remove_file(&place.target)?;
                }
                Action::FinishRestore => {
                    self.expect_restored(entry, &place.target, observer, index)?;
                    place.expect_installed(&place.aside, observer)?;
                    remove_file(&place.aside)?;
                }
                action => self.put_original_back(id, &place, action, observer)?,
            }
            observer(InstallEvent::AfterRestore(index));
            if matches!(actions[index], Action::Nothing | Action::RemoveAdded) {
                self.expect_restored(entry, &place.target, observer, index)?;
            }
        }
        Ok(())
    }

    /// Files are moved, not copied, because they can be very large.
    fn put_original_back(
        &self,
        id: TransactionId,
        place: &Place<'_>,
        action: Action,
        observer: &mut Observer<'_>,
    ) -> Result<(), InstallError> {
        let Place {
            target,
            aside,
            index,
            known,
            ..
        } = place;
        if action != Action::Restore {
            for parent in &place.missing {
                create_directory(&self.root.join(parent.as_path()))?;
            }
        }
        let backup = place.backup()?;
        // Some time has passed since the first look, so the files are checked again.
        match action {
            Action::Restore => {
                place.expect_installed(target, observer)?;
                move_file(target, aside)?;
            }
            Action::ResumeRestore => place.expect_installed(aside, observer)?,
            _ => known.expect_hash_phase(target, None, observer, "restoring", *index)?,
        }
        let has_aside = action != Action::RestoreMissing;
        move_file(&backup, target)?;
        let restored = self.expect_restored(place.entry, target, observer, *index);
        let Err(cause) = restored else {
            return if has_aside {
                remove_file(aside)
            } else {
                Ok(())
            };
        };
        let undone = move_file(target, &backup).and_then(|()| match has_aside {
            true => move_file(aside, target),
            false => Ok(()),
        });
        Err(match undone {
            Ok(()) => cause,
            Err(recovery) => InstallError::recovery_required(id, &cause, &recovery),
        })
    }

    /// Removes the folders that were created here, only if they are empty.
    fn remove_created_directories(&self, record: &Record) -> Result<(), InstallError> {
        for directory in record.created_directories.iter().rev() {
            let directory = self.root.join(directory.as_path());
            match root(&directory) {
                Ok(_) => {}
                Err(error) if is_missing(&error) => continue,
                Err(error) => return Err(error),
            }
            match fs::remove_dir(&directory) {
                Ok(()) => directory.parent().map_or(Ok(()), sync_directory)?,
                Err(error) if error.kind() == ErrorKind::DirectoryNotEmpty => {}
                Err(error) => return Err(error.into()),
            }
        }
        Ok(())
    }
}
