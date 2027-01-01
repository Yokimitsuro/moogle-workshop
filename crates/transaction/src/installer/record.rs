//! Saves and reads the state of a transaction.

use crate::disk::{MAX_ENTRIES, Observer, emit, node, portable, publish, read_bounded, root};
use crate::installer::{FileInstaller, InstallError, InstallEvent};
use crate::{TransactionJournal, TransactionState};
use moogle_domain::{InstallPath, TransactionId};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use tempfile::NamedTempFile;

pub(super) const MAX_JOURNAL: u64 = 16 * 1024 * 1024;
const JOURNAL: &str = "journal.json";

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Record {
    pub(super) root: PathBuf,
    pub(super) journal: TransactionJournal,
    /// Folders that did not exist. They are written here before they are created.
    #[serde(default)]
    pub(super) created_directories: Vec<InstallPath>,
}

impl Record {
    /// Checks that the paths are the ones that this program writes.
    fn check(&self) -> Result<(), InstallError> {
        let entries = &self.journal.entries;
        if entries.is_empty()
            || entries.len() > MAX_ENTRIES
            || self.created_directories.len() > MAX_ENTRIES
        {
            return Err(InstallError::Limit);
        }
        let mut files = BTreeSet::new();
        // The folders of the files, and whether everything in them is new.
        let mut folders = BTreeMap::new();
        for (index, entry) in entries.iter().enumerate() {
            let is_new = entry.original_digest.is_none();
            for folder in entry.destination.as_path().ancestors().skip(1) {
                *folders.entry(folder).or_insert(true) &= is_new;
            }
            let backup = entry.original_digest.map(|_| backup_path(index));
            if !files.insert(portable(&entry.destination)?)
                || entry.staged_path != staged_path(index)
                || entry.backup_path != backup
            {
                return Err(InstallError::Invalid("journal entry mapping"));
            }
        }
        let mut directories = BTreeSet::new();
        for directory in &self.created_directories {
            let key = portable(directory)?;
            let has_only_new_files = folders.get(directory.as_path()) == Some(&true);
            if files.contains(&key) || !directories.insert(key) || !has_only_new_files {
                return Err(InstallError::Invalid("journal directory mapping"));
            }
        }
        Ok(())
    }
}

pub(super) fn staged_path(index: usize) -> InstallPath {
    generated_path(format!("staged/{index}.bin"))
}

pub(super) fn backup_path(index: usize) -> InstallPath {
    generated_path(format!("backups/{index}.bin"))
}

fn generated_path(path: String) -> InstallPath {
    InstallPath::new(path).expect("generated relative path")
}

/// Replaces the saved state in one step, so a cut never leaves half of it.
pub(super) fn write_record(directory: &Path, record: &Record) -> Result<(), InstallError> {
    node(directory, true)?;
    let path = directory.join(JOURNAL);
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

impl FileInstaller {
    pub(super) fn directory(&self, id: TransactionId) -> PathBuf {
        self.workspace.join(id.to_string())
    }

    /// Saves the new state before going on.
    pub(super) fn save_state(
        &self,
        record: &mut Record,
        state: TransactionState,
    ) -> Result<(), InstallError> {
        record
            .journal
            .transition(state)
            .map_err(|_| InstallError::Invalid("state transition"))?;
        write_record(&self.directory(record.journal.id), record)
    }

    /// The same, and tells it. It can be cancelled here.
    pub(super) fn transition(
        &self,
        record: &mut Record,
        state: TransactionState,
        observer: &mut Observer<'_>,
    ) -> Result<(), InstallError> {
        self.save_state(record, state)?;
        emit(observer, InstallEvent::State(state))
    }

    pub(super) fn load(&self, id: TransactionId) -> Result<Record, InstallError> {
        // The folders could have changed since the last time.
        if root(&self.root)? != self.root {
            return Err(InstallError::Invalid("installation root changed"));
        }
        node(&self.workspace, true)?;
        let directory = self.directory(id);
        node(&directory, true)?;
        let bytes = read_bounded(&directory.join(JOURNAL), MAX_JOURNAL)?;
        let record: Record = serde_json::from_slice(&bytes)?;
        if record.root != self.root
            || record.journal.installation != self.installation
            || record.journal.id != id
            || record.journal.schema_version != 1
        {
            return Err(InstallError::Invalid("journal identity or schema"));
        }
        record.check()?;
        self.known.extend(&record.journal.known_files);
        Ok(record)
    }

    pub(super) fn load_committed(&self, id: TransactionId) -> Result<Record, InstallError> {
        let record = self.load(id)?;
        if record.journal.state() != TransactionState::Committed {
            return Err(InstallError::Invalid("transaction is not committed"));
        }
        Ok(record)
    }
}
