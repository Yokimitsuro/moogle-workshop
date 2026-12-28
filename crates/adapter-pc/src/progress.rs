//! Progress reports and cancellation.

use moogle_adapter_api::{BuildEvent, Observer};
use std::cell::RefCell;

use crate::error::{Error, Result};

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
