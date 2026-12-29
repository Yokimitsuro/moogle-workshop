//! Runs independent work on several threads while the calling thread keeps
//! reporting progress and can stop it.
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::Duration;

/// How often the calling thread looks for a cancellation between results.
const POLL: Duration = Duration::from_millis(20);
/// More threads only compete for the disk and for the game library's cache.
const MAX_THREADS: usize = 12;

/// Long tasks check this between blocks and return early with any error.
#[derive(Debug, Default)]
pub struct Stop(AtomicBool);

impl Stop {
    #[must_use]
    pub fn requested(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Failure<E> {
    Cancelled,
    Task(E),
}

/// Applies `work` to every item and returns the results in the same order.
///
/// `progress` runs on the calling thread with the number of finished items, at
/// least every few milliseconds; returning `false` cancels. After the first
/// failure no further item starts, and that error is returned: the ones after it
/// may only say that the work was stopped.
pub fn map<T, R, E>(
    items: &[T],
    progress: &mut dyn FnMut(usize) -> bool,
    work: impl Fn(&T, &Stop) -> Result<R, E> + Sync,
) -> Result<Vec<R>, Failure<E>>
where
    T: Sync,
    R: Send,
    E: Send,
{
    let stop = Stop::default();
    let next = AtomicUsize::new(0);
    let threads = std::thread::available_parallelism()
        .map_or(1, |count| count.get().div_ceil(2))
        .clamp(1, MAX_THREADS)
        .min(items.len());
    let mut results = Vec::with_capacity(items.len());
    results.resize_with(items.len(), || None);
    let mut failure = None;
    let mut cancelled = !progress(0);
    if cancelled {
        return Err(Failure::Cancelled);
    }
    std::thread::scope(|scope| {
        let (sender, receiver) = channel();
        for _ in 0..threads {
            let sender = sender.clone();
            let (stop, next, work) = (&stop, &next, &work);
            scope.spawn(move || {
                while !stop.requested() {
                    let index = next.fetch_add(1, Ordering::Relaxed);
                    let Some(item) = items.get(index) else { break };
                    if sender.send((index, work(item, stop))).is_err() {
                        break;
                    }
                }
            });
        }
        drop(sender);
        let mut finished = 0;
        loop {
            match receiver.recv_timeout(POLL) {
                Ok((index, Ok(result))) => {
                    results[index] = Some(result);
                    finished += 1;
                }
                Ok((_, Err(error))) => {
                    if !cancelled && failure.is_none() {
                        failure = Some(error);
                    }
                    stop.0.store(true, Ordering::Relaxed);
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
            if !cancelled && failure.is_none() && !progress(finished) {
                cancelled = true;
                stop.0.store(true, Ordering::Relaxed);
            }
        }
    });
    if cancelled {
        return Err(Failure::Cancelled);
    }
    if let Some(error) = failure {
        return Err(Failure::Task(error));
    }
    Ok(results
        .into_iter()
        .map(|result| result.expect("every item finished"))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn results_keep_the_order_of_the_items() {
        let items = (0..500).collect::<Vec<u32>>();
        let mut last = 0;
        let doubled = map(
            &items,
            &mut |finished| {
                assert!(finished >= last && finished <= 500);
                last = finished;
                true
            },
            |item, _| Ok::<_, ()>(item * 2),
        )
        .unwrap();
        assert_eq!(
            doubled,
            items.iter().map(|item| item * 2).collect::<Vec<_>>()
        );
        assert_eq!(last, 500);
        assert_eq!(
            map(&[] as &[u32], &mut |_| true, |_, _| Ok::<u32, ()>(1)),
            Ok(vec![])
        );
    }

    #[test]
    fn the_first_failure_stops_the_remaining_items() {
        let items = (0..10_000).collect::<Vec<u32>>();
        let started = AtomicUsize::new(0);
        let result = map(&items, &mut |_| true, |item, _| {
            started.fetch_add(1, Ordering::Relaxed);
            std::thread::sleep(Duration::from_millis(1));
            if *item == 3 { Err(*item) } else { Ok(()) }
        });
        assert_eq!(result, Err(Failure::Task(3)));
        assert!(started.load(Ordering::Relaxed) < 10_000);
    }

    #[test]
    fn a_stopped_task_does_not_hide_the_error() {
        let result = map(&[0, 1], &mut |_| true, |item, stop| {
            if *item == 1 {
                return Err("the real error");
            }
            for _ in 0..500 {
                if stop.requested() {
                    return Err("stopped");
                }
                std::thread::sleep(Duration::from_millis(1));
            }
            Ok(())
        });
        assert_eq!(result, Err(Failure::Task("the real error")));
    }

    #[test]
    fn cancellation_reaches_a_task_that_is_already_running() {
        let mut calls = 0;
        let result = map(
            &[()],
            &mut |_| {
                calls += 1;
                calls < 4
            },
            |(), stop| {
                while !stop.requested() {
                    std::thread::sleep(Duration::from_millis(1));
                }
                Err::<(), _>("interrupted")
            },
        );
        assert_eq!(result, Err(Failure::Cancelled));
        assert_eq!(
            map(&[()], &mut |_| false, |(), _| Ok::<(), ()>(())),
            Err(Failure::Cancelled)
        );
    }
}
