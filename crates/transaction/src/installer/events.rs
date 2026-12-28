//! What an installation tells while it works.

use crate::TransactionState;

/// The answer to an event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallControl {
    Continue,
    Cancel,
}

/// Bytes are counted for each file. A state is announced once it is saved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InstallEvent {
    State(TransactionState),
    Bytes {
        phase: &'static str,
        entry: usize,
        completed: u64,
        total: u64,
    },
    BeforeReplace(usize),
    AfterReplace(usize),
    BeforeRestore(usize),
    AfterRestore(usize),
}
