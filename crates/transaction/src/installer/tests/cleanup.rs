//! Deleting the copies that are not needed.

use super::*;
use crate::installer::cleanup::DISCARDED;

#[test]
fn completed_rollbacks_reclaim_payloads_and_leave_the_workspace_reusable() {
    let f = Fixture::new();
    let (plan, build) = f.build();
    let mut engine = f.open();
    let first = engine
        .install(&plan, &build, valid, &mut keep_going)
        .unwrap();
    engine.rollback(first, &mut keep_going).unwrap();
    assert!(engine.directory(first).exists());

    assert_eq!(engine.prune_rolled_back().unwrap(), 1);
    assert!(!engine.directory(first).exists());
    assert!(engine.transactions().unwrap().is_empty());
    f.original();

    let second = engine
        .install(&plan, &build, valid, &mut keep_going)
        .unwrap();
    assert_ne!(first, second);
    engine.rollback(second, &mut keep_going).unwrap();
    f.original();
}

#[test]
fn interrupted_cleanup_tombstone_is_ignored_and_retried_safely() {
    let f = Fixture::new();
    let (plan, build) = f.build();
    let mut engine = f.open();
    let id = engine
        .install(&plan, &build, valid, &mut keep_going)
        .unwrap();
    engine.rollback(id, &mut keep_going).unwrap();
    let discarded = engine.workspace.join(format!("{DISCARDED}{id}"));
    fs::rename(engine.directory(id), &discarded).unwrap();
    // The computer was turned off while the journal was being written.
    for name in [".tmpAb12cd", ".tmpEf34gh"] {
        fs::write(discarded.join(name), b"{").unwrap();
    }

    assert!(engine.transactions().unwrap().is_empty());
    assert_eq!(engine.prune_rolled_back().unwrap(), 0);
    assert!(!discarded.exists());
    f.original();
}
