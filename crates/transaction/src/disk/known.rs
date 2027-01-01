//! Large files that were already read, so they are not read again.
//!
//! A file with the same size and the same date, to the last fraction of a second, is the same file.
//! Moving it or giving it a second name changes neither.

use moogle_domain::Digest;
use serde::{Deserialize, Serialize};
use std::fs::Metadata;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::SystemTime;

/// Reading a smaller one takes no time.
pub(crate) const LARGE: u64 = 8 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct KnownFile {
    digest: Digest,
    size: u64,
    modified: SystemTime,
}

#[derive(Debug, Default)]
pub(crate) struct KnownFiles(Mutex<Vec<KnownFile>>);

impl KnownFiles {
    fn files(&self) -> MutexGuard<'_, Vec<KnownFile>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn digest(&self, file: &Metadata) -> Option<Digest> {
        let modified = file.modified().ok()?;
        let files = self.files();
        let is_same = |known: &&KnownFile| known.size == file.len() && known.modified == modified;
        let mut same = files.iter().filter(is_same).map(|known| known.digest);
        let digest = same.next()?;
        // Two files can have the same date in some disks. Then nothing is known.
        same.all(|other| other == digest).then_some(digest)
    }

    /// `before` and `after` are from around the time that the file was read.
    pub(crate) fn add(&self, digest: Digest, before: &Metadata, after: &Metadata) {
        let size = before.len();
        let (Ok(modified), Ok(last)) = (before.modified(), after.modified()) else {
            return;
        };
        if size >= LARGE && size == after.len() && modified == last {
            self.extend(&[KnownFile {
                digest,
                size,
                modified,
            }]);
        }
    }

    pub(crate) fn extend(&self, more: &[KnownFile]) {
        let mut files = self.files();
        for file in more {
            if !files.contains(file) {
                files.push(*file);
            }
        }
    }

    /// The ones with any of these digests.
    pub(crate) fn with_digests(&self, digests: &[Digest]) -> Vec<KnownFile> {
        let mut files = self.files().clone();
        files.retain(|file| digests.contains(&file.digest));
        files
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;

    #[test]
    fn two_files_with_the_same_size_and_date_are_not_known() {
        let folder = tempfile::tempdir().unwrap();
        let file = File::create(folder.path().join("a.bin")).unwrap();
        file.set_len(LARGE).unwrap();
        let metadata = file.metadata().unwrap();
        let known = KnownFiles::default();
        assert_eq!(known.digest(&metadata), None);
        for _ in 0..2 {
            known.add(Digest::new([1; 32]), &metadata, &metadata);
            assert_eq!(known.digest(&metadata), Some(Digest::new([1; 32])));
        }
        known.add(Digest::new([2; 32]), &metadata, &metadata);
        assert_eq!(known.digest(&metadata), None);
    }

    #[test]
    fn a_file_that_changed_while_it_was_read_is_not_known() {
        let folder = tempfile::tempdir().unwrap();
        let file = File::create(folder.path().join("a.bin")).unwrap();
        file.set_len(LARGE).unwrap();
        let before = file.metadata().unwrap();
        file.set_modified(SystemTime::UNIX_EPOCH).unwrap();
        let after = file.metadata().unwrap();
        let known = KnownFiles::default();
        known.add(Digest::new([1; 32]), &before, &after);
        assert_eq!(known.digest(&before), None);
        assert_eq!(known.digest(&after), None);
    }
}
