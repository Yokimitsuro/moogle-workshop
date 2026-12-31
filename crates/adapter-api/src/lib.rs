//! What the adapters of all the games have in common.

mod names;

use moogle_domain::ContentRef;
pub use moogle_parallel::Failure;
pub use names::GameNames;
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

/// Runs independent work on several threads. Each task gets an observer that only answers whether
/// it must stop; the one of the caller gets how many tasks are done.
pub fn in_parallel<T: Sync, R: Send, E: Send>(
    items: &[T],
    phase: &'static str,
    observer: &mut Observer<'_>,
    work: impl Fn(&T, &mut Observer<'_>) -> Result<R, E> + Sync,
) -> Result<Vec<R>, Failure<E>> {
    let total = items.len() as u64;
    moogle_parallel::map(
        items,
        &mut |completed| {
            observer(BuildEvent {
                phase,
                completed: completed as u64,
                total,
            })
        },
        |item, stop| work(item, &mut |_| !stop.requested()),
    )
}
