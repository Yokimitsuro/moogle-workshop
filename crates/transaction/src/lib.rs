//! Installs files in a game so that it can always go back to how it was.

mod build;
mod disk;
mod installer;
mod journal;
mod state;

pub use build::{StagedBuild, StagedBuildError, StagedChange};
/// The same key for every way to write a path that Windows accepts.
pub use disk::portable as portable_key;
pub use installer::{
    FileInstaller, InspectedFile, Inspection, InstallControl, InstallError, InstallEvent,
    InstallerScope, SharedFile, SharedFiles,
};
pub use journal::{JournalEntry, TransactionJournal, TransitionError};
pub use state::TransactionState;
