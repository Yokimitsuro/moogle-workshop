//! Deletes the copies that are not needed any more.

use crate::TransactionState;
use crate::disk::{MAX_ENTRIES, is_missing, node, sync_directory};
use crate::installer::{FileInstaller, InstallError};
use moogle_domain::TransactionId;
use std::fs;
use std::path::{Path, PathBuf};

pub(super) const DISCARDED: &str = ".discard-";
/// How the journal starts to be written. A power cut can leave it there.
const UNFINISHED: &str = ".tmp";

/// The transaction of a folder that was being deleted.
pub(super) fn discarded_id(name: &str) -> Option<TransactionId> {
    let value = name.strip_prefix(DISCARDED)?;
    let id = value.parse::<TransactionId>().ok()?;
    (value == id.to_string()).then_some(id)
}

impl FileInstaller {
    /// Deletes the transactions that were undone and returns how many there were.
    ///
    /// Their folder gets another name first. If the program is closed while it deletes them,
    /// the next time it continues.
    pub fn prune_rolled_back(&mut self) -> Result<usize, InstallError> {
        self.prune_discarded()?;
        let mut journals = self.transactions()?;
        journals.retain(|journal| journal.state() == TransactionState::RolledBack);
        for journal in &journals {
            let discarded = self.workspace.join(format!("{DISCARDED}{}", journal.id));
            if discarded.try_exists()? {
                return Err(InstallError::Invalid("duplicate discarded transaction"));
            }
            fs::rename(self.directory(journal.id), &discarded)?;
            sync_directory(&self.workspace)?;
            remove_transaction(&discarded)?;
            sync_directory(&self.workspace)?;
        }
        Ok(journals.len())
    }

    fn prune_discarded(&self) -> Result<(), InstallError> {
        node(&self.workspace, true)?;
        for (name, path) in list(&self.workspace, MAX_ENTRIES)? {
            if discarded_id(&name).is_some() {
                remove_transaction(&path)?;
                sync_directory(&self.workspace)?;
            }
        }
        Ok(())
    }
}

/// The names are read before anything is deleted.
fn list(directory: &Path, limit: usize) -> Result<Vec<(String, PathBuf)>, InstallError> {
    let mut entries = Vec::new();
    for entry in fs::read_dir(directory)? {
        if entries.len() >= limit {
            return Err(InstallError::Limit);
        }
        let entry = entry?;
        let name = entry
            .file_name()
            .into_string()
            .map_err(|_| InstallError::Invalid("transaction directory name"))?;
        entries.push((name, entry.path()));
    }
    Ok(entries)
}

/// Deletes only what this program writes. With anything else inside, it stops.
fn remove_transaction(directory: &Path) -> Result<(), InstallError> {
    if !exists(directory)? {
        return Ok(());
    }
    let entries = list(directory, MAX_ENTRIES)?;
    let is_file = |name: &str| name == "journal.json" || name.starts_with(UNFINISHED);
    let is_known = |name: &str| is_file(name) || matches!(name, "staged" | "backups" | "working");
    if !entries.iter().all(|(name, _)| is_known(name)) {
        return Err(InstallError::Invalid("discarded transaction entry"));
    }
    for (name, path) in entries {
        if is_file(&name) {
            node(&path, false)?;
            fs::remove_file(path)?;
        } else {
            remove_files(&path)?;
        }
    }
    fs::remove_dir(directory)?;
    Ok(())
}

fn remove_files(directory: &Path) -> Result<(), InstallError> {
    if !exists(directory)? {
        return Ok(());
    }
    let files = list(directory, MAX_ENTRIES)?;
    for (_, path) in &files {
        node(path, false)?;
    }
    for (_, path) in files {
        fs::remove_file(path)?;
    }
    fs::remove_dir(directory)?;
    Ok(())
}

fn exists(directory: &Path) -> Result<bool, InstallError> {
    match node(directory, true) {
        Ok(_) => Ok(true),
        Err(error) if is_missing(&error) => Ok(false),
        Err(error) => Err(error),
    }
}
