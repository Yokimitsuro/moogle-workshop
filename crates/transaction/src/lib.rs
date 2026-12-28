//! Transaction contracts and recoverable installation state.

mod filesystem;
mod filesystem_io;
pub use filesystem::{
    FileInstaller, InspectedFile, Inspection, InstallControl, InstallError, InstallEvent,
    InstallerScope, SharedFile, SharedFiles,
};

use moogle_domain::{Digest, InstallPath, InstallationId, PatchPlan, PlanId, TransactionId};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::PathBuf;
use thiserror::Error;

/// Durable transaction state. Transitions are validated by [`TransactionJournal`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransactionState {
    /// Inputs are known and the installation is untouched.
    Planned,
    /// All replacement content exists under the staging root.
    Staged,
    /// Adapter and structural validation passed.
    Validated,
    /// Every destination has a verified recovery source.
    BackedUp,
    /// Destination replacement has started.
    Committing,
    /// Every installed destination matches the planned digest.
    Committed,
    /// Restoration has started and must be resumed after interruption.
    RollingBack,
    /// Original destination state has been restored.
    RolledBack,
}

impl TransactionState {
    const fn can_transition_to(self, next: Self) -> bool {
        matches!(
            (self, next),
            (Self::Planned, Self::Staged)
                | (Self::Staged, Self::Validated)
                | (Self::Validated, Self::BackedUp)
                | (Self::BackedUp, Self::Committing)
                | (Self::Committing, Self::Committed)
                | (Self::Planned, Self::RolledBack)
                | (Self::Staged, Self::RolledBack)
                | (Self::Validated, Self::RolledBack)
                | (Self::BackedUp, Self::RolledBack)
                | (Self::Committing, Self::RolledBack)
                | (Self::Committed, Self::RolledBack)
                | (
                    Self::Planned
                        | Self::Staged
                        | Self::Validated
                        | Self::BackedUp
                        | Self::Committing
                        | Self::Committed,
                    Self::RollingBack
                )
                | (Self::RollingBack, Self::RolledBack)
        )
    }
}

/// One staged replacement produced by a game adapter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StagedChange {
    /// Destination relative to the installation root.
    pub destination: InstallPath,
    /// Source relative to the transaction staging root.
    pub staged_path: InstallPath,
    /// Digest required after commit.
    pub new_digest: Digest,
    /// Digest expected before commit, or `None` when adding a file.
    pub original_digest: Option<Digest>,
}

/// Validated shape of adapter output before any installation write.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StagedBuild {
    /// Patch plan that produced the output.
    pub plan_id: PlanId,
    /// Host directory containing staged files.
    pub staging_root: PathBuf,
    /// Files to install.
    pub changes: Vec<StagedChange>,
}

/// A durable entry recorded before a destination can change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JournalEntry {
    /// Destination relative to the installation root.
    pub destination: InstallPath,
    /// Staged source relative to the staging root.
    pub staged_path: InstallPath,
    /// Backup location relative to the transaction backup root.
    pub backup_path: Option<InstallPath>,
    /// Original digest, when a destination previously existed.
    pub original_digest: Option<Digest>,
    /// Required digest after commit.
    pub new_digest: Digest,
}

/// Durable record used to resume commit or rollback after interruption.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransactionJournal {
    /// Journal schema version.
    pub schema_version: u32,
    /// Unique transaction identity.
    pub id: TransactionId,
    /// Installation being modified.
    pub installation: InstallationId,
    /// Immutable plan being installed.
    pub plan_id: PlanId,
    /// Application selection fingerprint, recorded only after commit.
    #[serde(default)]
    pub selection_key: Option<Digest>,
    /// Last durable state.
    state: TransactionState,
    /// Destinations and expected digests.
    pub entries: Vec<JournalEntry>,
}

impl TransactionJournal {
    /// Creates a journal before staging starts.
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
        }
    }

    /// Moves to an allowed state. Callers must persist the journal before the next side effect.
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

    /// Returns the last durable transaction state.
    #[must_use]
    pub const fn state(&self) -> TransactionState {
        self.state
    }
}

/// Invalid transaction state transition.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("cannot transition a transaction from {current:?} to {requested:?}")]
pub struct TransitionError {
    /// Current durable state.
    pub current: TransactionState,
    /// Requested next state.
    pub requested: TransactionState,
}

/// Structural error in staged adapter output.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum StagedBuildError {
    /// The adapter output belongs to another patch plan.
    #[error("staged build belongs to plan {actual}, expected {expected}")]
    PlanMismatch {
        /// Expected plan.
        expected: PlanId,
        /// Plan recorded by the build.
        actual: PlanId,
    },
    /// More than one staged change targets the same installation path.
    #[error("staged build contains duplicate destination '{0:?}'")]
    DuplicateDestination(InstallPath),
}

impl StagedBuild {
    /// Validates that adapter output can be bound to a plan.
    pub fn validate_for(&self, plan: &PatchPlan) -> Result<(), StagedBuildError> {
        if self.plan_id != plan.id() {
            return Err(StagedBuildError::PlanMismatch {
                expected: plan.id(),
                actual: self.plan_id,
            });
        }

        let mut destinations = BTreeSet::new();
        for change in &self.changes {
            if !destinations.insert(change.destination.clone()) {
                return Err(StagedBuildError::DuplicateDestination(
                    change.destination.clone(),
                ));
            }
        }
        Ok(())
    }
}

/// Error returned by a journal store or installer implementation.
#[derive(Debug, Error)]
pub enum TransactionError {
    /// Adapter output was structurally invalid.
    #[error(transparent)]
    InvalidBuild(#[from] StagedBuildError),
    /// A state transition violated the transaction state machine.
    #[error(transparent)]
    InvalidTransition(#[from] TransitionError),
    /// Filesystem or durable journal operation failed.
    #[error("transaction I/O failed: {0}")]
    Io(#[from] std::io::Error),
    /// Implementation-specific validation or recovery failure.
    #[error("transaction failed: {0}")]
    Other(String),
}

/// Durable storage for transaction journals.
pub trait JournalStore: Send + Sync {
    /// Persists the complete journal atomically before the next side effect.
    fn persist(&self, journal: &TransactionJournal) -> Result<(), TransactionError>;

    /// Loads one journal for recovery.
    fn load(&self, id: TransactionId) -> Result<TransactionJournal, TransactionError>;
}

/// The only product boundary allowed to replace files in an installation.
pub trait Installer: Send + Sync {
    /// Binds validated staged output to a durable journal and verified recovery sources.
    fn prepare(
        &self,
        plan: &PatchPlan,
        build: &StagedBuild,
    ) -> Result<TransactionJournal, TransactionError>;

    /// Commits staged output, persisting the journal at every state boundary.
    fn commit(&self, journal: &mut TransactionJournal) -> Result<(), TransactionError>;

    /// Restores the exact state recorded before commit.
    fn rollback(&self, journal: &mut TransactionJournal) -> Result<(), TransactionError>;

    /// Continues or rolls back an interrupted transaction according to its journal.
    fn recover(&self, journal: &mut TransactionJournal) -> Result<(), TransactionError>;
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

    #[test]
    fn staged_build_rejects_duplicate_destinations() {
        let installation = InstallationId::new();
        let plan = PatchPlan::new(installation, Vec::new()).expect("empty plan is valid");
        let destination = InstallPath::new("packages/game.pkg").expect("valid path");
        let change = StagedChange {
            destination,
            staged_path: InstallPath::new("output/game.pkg").expect("valid path"),
            new_digest: Digest::new([1; 32]),
            original_digest: Some(Digest::new([0; 32])),
        };
        let build = StagedBuild {
            plan_id: plan.id(),
            staging_root: PathBuf::from("staging"),
            changes: vec![change.clone(), change],
        };

        assert!(matches!(
            build.validate_for(&plan),
            Err(StagedBuildError::DuplicateDestination(_))
        ));
    }
}
