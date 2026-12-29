//! Works on many small files at the same time.

use moogle_parallel::Failure;
use std::sync::mpsc::channel;

use crate::disk::Observer;
use crate::{InstallControl, InstallError};

/// The packages of a game are few and very large, so those go one by one.
pub(crate) const MANY: usize = 32;

/// Runs `work` with every item. The observer is always called on this thread.
pub(crate) fn each<T: Sync, R: Send>(
    items: &[T],
    observer: &mut Observer<'_>,
    work: impl Fn(usize, &T, &mut Observer<'_>) -> Result<R, InstallError> + Sync,
) -> Result<Vec<R>, InstallError> {
    let numbered = items.iter().enumerate();
    if items.len() < MANY {
        return numbered
            .map(|(index, item)| work(index, item, observer))
            .collect();
    }
    let (sender, events) = channel();
    let mut tell = || {
        events
            .try_iter()
            .all(|event| observer(event) == InstallControl::Continue)
    };
    let numbered = numbered.collect::<Vec<_>>();
    let results = moogle_parallel::map(&numbered, &mut |_| tell(), |(index, item), stop| {
        work(*index, item, &mut |event| {
            // The other side only disappears when the work has already stopped.
            let _ = sender.send(event);
            if stop.requested() {
                InstallControl::Cancel
            } else {
                InstallControl::Continue
            }
        })
    });
    match results {
        Ok(results) if tell() => Ok(results),
        Ok(_) | Err(Failure::Cancelled) => Err(InstallError::Cancelled),
        Err(Failure::Task(error)) => Err(error),
    }
}
