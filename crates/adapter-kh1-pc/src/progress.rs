//! Progress reports and cancellation.

use std::cell::RefCell;

use crate::error::{Error, Result};

#[derive(Debug, Clone)]
pub struct BuildEvent {
    pub phase: &'static str,
    pub completed: u64,
    pub total: u64,
}

pub type Observer<'a> = dyn FnMut(BuildEvent) -> bool + 'a;

/// Lets the format libraries report progress and ask whether they must stop.
pub(crate) fn stop_check<'a>(
    observer: &'a mut Observer<'_>,
    phase: &'static str,
    completed: u64,
    total: u64,
) -> impl Fn() -> bool + 'a {
    let observer = RefCell::new(observer);
    move || {
        !(observer.borrow_mut())(BuildEvent {
            phase,
            completed,
            total,
        })
    }
}

/// Reports progress and stops the work if the observer asks for it.
pub(crate) fn check(
    observer: &mut Observer<'_>,
    phase: &'static str,
    completed: u64,
    total: u64,
) -> Result<()> {
    if !observer(BuildEvent {
        phase,
        completed,
        total,
    }) {
        return Err(Error::Cancelled);
    }
    Ok(())
}
