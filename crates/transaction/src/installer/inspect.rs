//! Compares what was installed with what is on disk now. It never changes a file.

use crate::JournalEntry;
use crate::disk::{Observer, destination_at, each, file_at, length};
use crate::installer::record::Record;
use crate::installer::rollback::aside_path;
use crate::installer::{FileInstaller, InstallError};
use moogle_domain::{Digest, InstallPath, TransactionId};
use std::path::PathBuf;

/// An installed file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InspectedFile {
    pub destination: InstallPath,
    pub original_digest: Option<Digest>,
    /// It belongs to another program now, so restoring does not touch it.
    pub kept: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Inspection {
    pub files: Vec<InspectedFile>,
    /// Every file is exactly as it was installed.
    pub intact: bool,
}

impl FileInstaller {
    /// Checks that every file is as it was installed.
    pub fn verify_committed(
        &self,
        id: TransactionId,
        observer: &mut Observer<'_>,
    ) -> Result<(), InstallError> {
        self.expect_installed(&self.load_committed(id)?, observer)
    }

    pub(super) fn expect_installed(
        &self,
        record: &Record,
        observer: &mut Observer<'_>,
    ) -> Result<(), InstallError> {
        each(
            &record.journal.entries,
            observer,
            |index, entry, observer| {
                let target = file_at(&self.root, &entry.destination)?;
                let installed = Some(entry.new_digest);
                self.known.expect_hash(&target, installed, observer, index)
            },
        )
        .map(|_| ())
    }

    /// The same, but the shared files can be different.
    pub fn inspect_committed(
        &self,
        id: TransactionId,
        observer: &mut Observer<'_>,
    ) -> Result<Inspection, InstallError> {
        let entries = self.load_committed(id)?.journal.entries;
        let digests = each(&entries, observer, |index, entry, observer| {
            let target = self.target(entry)?;
            let current = self.known.hash(&target, observer, index)?;
            if current != Some(entry.new_digest) && self.shared_file(entry).is_none() {
                return Err(InstallError::Changed(target));
            }
            Ok(current)
        })?;
        let files = || entries.iter().zip(digests.iter().copied());
        let taken_over =
            files().any(|(entry, current)| self.written_by_another_program(entry, current));
        Ok(Inspection {
            intact: files().all(|(entry, current)| current == Some(entry.new_digest)),
            files: files()
                .map(|(entry, current)| InspectedFile {
                    destination: entry.destination.clone(),
                    original_digest: entry.original_digest,
                    kept: self.written_by_another_program(entry, current)
                        || (taken_over && self.relied_on_by_another_program(entry, current)),
                })
                .collect(),
        })
    }

    /// The number of files and bytes that checking them reads, to show the progress.
    pub fn estimated_verify_work(&self, id: TransactionId) -> Result<(usize, u64), InstallError> {
        let entries = self.load_committed(id)?.journal.entries;
        let mut total = 0_u64;
        for entry in &entries {
            total = add(total, length(&self.target(entry)?)?)?;
        }
        Ok((entries.len(), total))
    }

    /// The number of files and the most bytes that restoring them reads.
    pub fn estimated_rollback_work(&self, id: TransactionId) -> Result<(usize, u64), InstallError> {
        let journal = self.load(id)?.journal;
        let count = journal.entries.len();
        if !journal.state().may_change_files() {
            return Ok((count, 0));
        }
        let directory = self.directory(id);
        let mut total = 0_u64;
        for (index, entry) in journal.entries.iter().enumerate() {
            let backup = match &entry.backup_path {
                Some(path) => length(&file_at(&directory, path)?)?,
                None => 0,
            };
            let current = length(&self.target(entry)?)?;
            let aside = length(&aside_path(&directory, index))?;
            // Each one is read before starting and again at its turn.
            for length in [current, backup, aside] {
                total = add(add(total, length)?, length)?;
            }
        }
        Ok((count, total))
    }

    fn target(&self, entry: &JournalEntry) -> Result<PathBuf, InstallError> {
        destination_at(&self.root, &entry.destination, true).map(|(target, _)| target)
    }
}

fn add(total: u64, length: u64) -> Result<u64, InstallError> {
    total.checked_add(length).ok_or(InstallError::Limit)
}
