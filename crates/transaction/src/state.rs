//! The steps of an installation.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransactionState {
    /// Nothing was done yet.
    Planned,
    /// The new files are ready in the workspace.
    Staged,
    /// The new files were checked.
    Validated,
    /// The files of the game have a copy.
    BackedUp,
    /// The files of the game are being replaced.
    Committing,
    /// The new files are in the game.
    Committed,
    /// The original files are being put back. It must be finished.
    RollingBack,
    /// The original files are back.
    RolledBack,
}

impl TransactionState {
    pub(crate) const fn can_transition_to(self, next: Self) -> bool {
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

    /// Whether some file of the game could be different from the original.
    pub(crate) const fn may_change_files(self) -> bool {
        matches!(self, Self::Committing | Self::Committed | Self::RollingBack)
    }
}
