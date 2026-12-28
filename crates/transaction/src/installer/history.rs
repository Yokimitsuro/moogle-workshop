//! The transactions of an installation.

use crate::disk::{MAX_ENTRIES, Observer, node, sync_directory};
use crate::installer::cleanup::discarded_id;
use crate::installer::record::write_record;
use crate::installer::{FileInstaller, InstallError};
use crate::{TransactionJournal, TransactionState};
use moogle_domain::{Digest, TransactionId};
use std::fs;

impl FileInstaller {
    /// Every transaction, finished or not. If one is damaged, nothing can be installed.
    pub fn transactions(&self) -> Result<Vec<TransactionJournal>, InstallError> {
        node(&self.workspace, true)?;
        let mut journals = Vec::new();
        for (count, entry) in fs::read_dir(&self.workspace)?.enumerate() {
            if count > MAX_ENTRIES {
                return Err(InstallError::Limit);
            }
            let name = entry?.file_name();
            let name = name
                .to_str()
                .ok_or(InstallError::Invalid("transaction directory name"))?;
            if matches!(name, "owner.json" | "lock")
                || name.starts_with(".prepare-")
                || discarded_id(name).is_some()
            {
                continue;
            }
            let id = name
                .parse::<TransactionId>()
                .map_err(|_| InstallError::Invalid("transaction directory name"))?;
            if name != id.to_string() {
                return Err(InstallError::Invalid("noncanonical transaction ID"));
            }
            journals.push(self.load(id)?.journal);
        }
        journals.sort_by_key(|journal| journal.id);
        Ok(journals)
    }

    /// Only one transaction can be in the game.
    pub(super) fn expect_nothing_installed(&self) -> Result<(), InstallError> {
        let journals = self.transactions()?;
        let pending = journals
            .iter()
            .find(|journal| journal.state() != TransactionState::RolledBack);
        match pending {
            Some(journal) => Err(InstallError::Pending(journal.id)),
            None => Ok(()),
        }
    }

    /// Undoes what was left halfway. What was fully installed stays.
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

    /// Saves which mods and options were installed. Without it, a selection never counts as
    /// already installed.
    pub fn remember_selection(
        &mut self,
        id: TransactionId,
        key: Digest,
    ) -> Result<(), InstallError> {
        let mut record = self.load_committed(id)?;
        record.journal.selection_key = Some(key);
        write_record(&self.directory(id), &record)
    }

    /// Moves a transaction to another scope of the same game. Both are locked.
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
        self.load_committed(id)?;
        if destination.directory(id).try_exists()? {
            return Err(InstallError::Invalid(
                "transaction already exists in destination scope",
            ));
        }
        destination.expect_nothing_installed()?;
        fs::rename(self.directory(id), destination.directory(id))?;
        sync_directory(&self.workspace)?;
        sync_directory(&destination.workspace)
    }
}
