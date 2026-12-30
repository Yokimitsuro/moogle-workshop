use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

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
