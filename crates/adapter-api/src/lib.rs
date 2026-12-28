//! What the adapters of all the games have in common.

use moogle_domain::ContentRef;
use std::io::Write;
use thiserror::Error;

/// Gives an adapter the files of the mods.
pub trait ContentProvider: Send + Sync {
    /// Writes a file, after checking its size and digest.
    fn copy_to(&self, content: &ContentRef, writer: &mut dyn Write) -> Result<(), AdapterError>;
}

#[derive(Debug, Error)]
pub enum AdapterError {
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error("adapter operation cancelled")]
    Cancelled,
    #[error("adapter failed: {0}")]
    Other(String),
}

/// How much of a step is done.
#[derive(Debug, Clone)]
pub struct BuildEvent {
    pub phase: &'static str,
    pub completed: u64,
    pub total: u64,
}

/// Receives the progress. If it returns `false`, the work stops.
pub type Observer<'a> = dyn FnMut(BuildEvent) -> bool + 'a;
