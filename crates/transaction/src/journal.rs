//! What is written on disk to finish or undo an installation after a cut.

use crate::disk::KnownFile;
use crate::state::TransactionState;
use moogle_domain::{Digest, InstallPath, InstallationId, PlanId, TransactionId};
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JournalEntry {
    /// Its path in the game.
    pub destination: InstallPath,
    /// The new file, in the folder of the transaction.
    pub staged_path: InstallPath,
    /// The copy of the original, in the folder of the transaction.
    pub backup_path: Option<InstallPath>,
    /// `None` if the game did not have the file.
    pub original_digest: Option<Digest>,
    pub new_digest: Digest,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransactionJournal {
    pub schema_version: u32,
    pub id: TransactionId,
    pub installation: InstallationId,
    pub plan_id: PlanId,
    /// The mods and options that were installed.
    #[serde(default)]
    pub selection_key: Option<Digest>,
    state: TransactionState,
    pub entries: Vec<JournalEntry>,
    /// Its large files, so they are not read again while nobody changes them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) known_files: Vec<KnownFile>,
}

impl TransactionJournal {
    #[must_use]
    pub fn new(installation: InstallationId, plan_id: PlanId) -> Self {
        Self {
            schema_version: 1,
            id: TransactionId::new(),
            installation,
            plan_id,
            selection_key: None,
            state: TransactionState::Planned,
            entries: Vec::new(),
            known_files: Vec::new(),
        }
    }

    /// Goes to the next state, if it can follow the current one.
    pub fn transition(&mut self, next: TransactionState) -> Result<(), TransitionError> {
        if !self.state.can_transition_to(next) {
            return Err(TransitionError {
                current: self.state,
                requested: next,
            });
        }
        self.state = next;
        Ok(())
    }

    #[must_use]
    pub const fn state(&self) -> TransactionState {
        self.state
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("cannot transition a transaction from {current:?} to {requested:?}")]
pub struct TransitionError {
    pub current: TransactionState,
    pub requested: TransactionState,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_the_happy_path() {
        let mut journal = TransactionJournal::new(InstallationId::new(), PlanId::new());
        for state in [
            TransactionState::Staged,
            TransactionState::Validated,
            TransactionState::BackedUp,
            TransactionState::Committing,
            TransactionState::Committed,
        ] {
            journal
                .transition(state)
                .expect("transition should be valid");
        }
    }

    #[test]
    fn rejects_skipped_state_boundaries() {
        let mut journal = TransactionJournal::new(InstallationId::new(), PlanId::new());
        let error = journal
            .transition(TransactionState::Committed)
            .expect_err("commit cannot skip staging and validation");
        assert_eq!(error.current, TransactionState::Planned);
    }

    #[test]
    fn allows_rollback_from_every_non_terminal_phase() {
        let states = [
            TransactionState::Planned,
            TransactionState::Staged,
            TransactionState::Validated,
            TransactionState::BackedUp,
            TransactionState::Committing,
            TransactionState::Committed,
        ];

        for state in states {
            let mut journal = TransactionJournal::new(InstallationId::new(), PlanId::new());
            journal.state = state;
            journal
                .transition(TransactionState::RolledBack)
                .expect("rollback should be valid");
        }
    }
}
