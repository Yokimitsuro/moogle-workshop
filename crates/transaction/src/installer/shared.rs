//! Files that other programs also write, such as the settings of a loader.

use crate::JournalEntry;
use crate::disk::{Observer, hash_phase};
use crate::installer::{FileInstaller, InstallError};
use moogle_domain::Digest;
use std::path::Path;

/// A file that other programs can also write. Any other file must be exactly as it was
/// installed, or nothing is restored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SharedFile {
    /// A version written by another program is kept as it is.
    Settings,
    /// The same. If another program wrote any shared file, a file that was added here also
    /// stays, because that program needs it now.
    Runtime,
}

/// Says which files are shared. Their paths have forward slashes.
pub type SharedFiles = fn(&str) -> Option<SharedFile>;

impl FileInstaller {
    /// Says which files other programs also write. At first there are none.
    pub fn set_shared_files(&mut self, shared: SharedFiles) {
        self.shared = shared;
    }

    pub(super) fn shared_file(&self, entry: &JournalEntry) -> Option<SharedFile> {
        let path = entry.destination.as_path().to_str()?.replace('\\', "/");
        (self.shared)(&path)
    }

    /// Whether another program wrote this file, from what it has now.
    pub(super) fn written_by_another_program(
        &self,
        entry: &JournalEntry,
        current: Option<Digest>,
    ) -> bool {
        current.is_some_and(|current| {
            current != entry.new_digest && Some(current) != entry.original_digest
        }) && self.shared_file(entry).is_some()
    }

    /// Checks that the original is back. Another program can write a shared file right after that,
    /// and then it stays.
    pub(super) fn expect_restored(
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

    /// Whether another program could need this file, which nobody changed.
    pub(super) fn relied_on_by_another_program(
        &self,
        entry: &JournalEntry,
        current: Option<Digest>,
    ) -> bool {
        entry.original_digest.is_none()
            && current == Some(entry.new_digest)
            && self.shared_file(entry) == Some(SharedFile::Runtime)
    }
}
