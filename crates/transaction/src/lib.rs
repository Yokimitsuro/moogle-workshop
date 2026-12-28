//! Installs files in a game so that it can always go back to how it was.

mod build;
mod disk;
mod installer;
mod journal;
mod state;

pub use build::{StagedBuild, StagedBuildError, StagedChange};
pub use installer::{
    FileInstaller, InspectedFile, Inspection, InstallControl, InstallError, InstallEvent,
    InstallerScope, SharedFile, SharedFiles,
};
pub use journal::{JournalEntry, TransactionJournal, TransitionError};
pub use state::TransactionState;
