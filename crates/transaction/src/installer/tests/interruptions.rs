//! Cancelling, or closing the program, at any point.

use super::*;

#[test]
fn cancellation_at_every_observed_checkpoint_restores_and_does_not_block_retry() {
    let baseline = Fixture::new();
    let (plan, build) = baseline.build();
    let mut count = 0;
    baseline
        .open()
        .install(&plan, &build, valid, &mut |_| {
            count += 1;
            InstallControl::Continue
        })
        .unwrap();
    for stop in 0..count {
        let f = Fixture::new();
        let (plan, build) = f.build();
        let mut engine = f.open();
        let mut seen = 0;
        let result = engine.install(&plan, &build, valid, &mut |_| {
            let cancel = seen == stop;
            seen += 1;
            if cancel {
                InstallControl::Cancel
            } else {
                InstallControl::Continue
            }
        });
        match result {
            Ok(id) => engine.rollback(id, &mut keep_going).unwrap(), // Cancellation after commit is too late.
            Err(InstallError::Cancelled) => (),
            Err(error) => panic!("checkpoint {stop}: {error}"),
        }
        f.original();
        assert!(
            engine
                .transactions()
                .unwrap()
                .iter()
                .all(|j| j.state() == TransactionState::RolledBack)
        );
    }
}

#[test]
fn interruption_at_every_durable_state_and_replace_boundary_recovers() {
    let stops = [
        InstallEvent::State(TransactionState::Planned),
        InstallEvent::State(TransactionState::Staged),
        InstallEvent::State(TransactionState::Validated),
        InstallEvent::State(TransactionState::BackedUp),
        InstallEvent::State(TransactionState::Committing),
        InstallEvent::BeforeReplace(0),
        InstallEvent::AfterReplace(0),
        InstallEvent::BeforeReplace(1),
        InstallEvent::AfterReplace(1),
        InstallEvent::BeforeReplace(2),
        InstallEvent::AfterReplace(2),
        InstallEvent::State(TransactionState::Committed),
    ];
    for stop in stops {
        let f = Fixture::new();
        let (plan, build) = f.build();
        let mut engine = f.open();
        let result = catch_unwind(AssertUnwindSafe(|| {
            engine.install(&plan, &build, valid, &mut |event| {
                assert_ne!(event, stop, "simulated interruption");
                InstallControl::Continue
            })
        }));
        assert!(result.is_err());
        drop(engine);
        let mut recovered = f.open();
        recovered.recover(&mut keep_going).unwrap();
        recovered.recover(&mut keep_going).unwrap();
        let journal = recovered.transactions().unwrap().remove(0);
        if stop == InstallEvent::State(TransactionState::Committed) {
            f.installed();
            recovered.rollback(journal.id, &mut keep_going).unwrap();
        }
        f.original();
    }
}

#[test]
fn interrupted_rollback_resumes_and_ignores_cancellation() {
    for stop in [
        InstallEvent::State(TransactionState::RollingBack),
        InstallEvent::BeforeRestore(2),
        InstallEvent::AfterRestore(2),
        InstallEvent::BeforeRestore(1),
        InstallEvent::AfterRestore(1),
        InstallEvent::BeforeRestore(0),
        InstallEvent::AfterRestore(0),
    ] {
        let f = Fixture::new();
        let (plan, build) = f.build();
        let mut engine = f.open();
        let id = engine
            .install(&plan, &build, valid, &mut keep_going)
            .unwrap();
        let mut rolling_back = false;
        assert!(
            catch_unwind(AssertUnwindSafe(|| engine.rollback(id, &mut |event| {
                if event == InstallEvent::State(TransactionState::RollingBack) {
                    rolling_back = true;
                }
                assert_ne!(event, stop, "interrupted restoration");
                if rolling_back {
                    InstallControl::Cancel
                } else {
                    InstallControl::Continue
                }
            })))
            .is_err()
        );
        drop(engine);
        f.open().recover(&mut |_| InstallControl::Cancel).unwrap();
        f.original();
    }
}

#[test]
fn rollback_resumes_after_the_installed_file_was_displaced() {
    let f = Fixture::new();
    let (plan, build) = f.build();
    let mut engine = f.open();
    let id = engine
        .install(&plan, &build, valid, &mut keep_going)
        .unwrap();
    let transaction = engine.directory(id);
    let displaced = transaction.join("working/restore-0.bin");
    fs::rename(f.game().join("a.bin"), &displaced).unwrap();

    assert!(engine.estimated_rollback_work(id).unwrap().1 > 0);
    engine.rollback(id, &mut keep_going).unwrap();

    f.original();
    assert!(!displaced.exists());
    assert_eq!(
        fs::read_dir(transaction.join("backups")).unwrap().count(),
        0
    );
}

#[test]
fn rollback_finishes_after_the_backup_was_published() {
    let f = Fixture::new();
    let (plan, build) = f.build();
    let mut engine = f.open();
    let id = engine
        .install(&plan, &build, valid, &mut keep_going)
        .unwrap();
    let transaction = engine.directory(id);
    let target = f.game().join("a.bin");
    let displaced = transaction.join("working/restore-0.bin");
    fs::rename(&target, &displaced).unwrap();
    fs::rename(transaction.join("backups/0.bin"), &target).unwrap();

    assert!(engine.estimated_rollback_work(id).unwrap().1 > 0);
    engine.rollback(id, &mut keep_going).unwrap();

    f.original();
    assert!(!displaced.exists());
    assert_eq!(
        fs::read_dir(transaction.join("backups")).unwrap().count(),
        0
    );
}

#[test]
fn committed_rollback_can_cancel_during_read_only_preflight_and_retry() {
    let f = Fixture::new();
    let (plan, build) = f.build();
    let mut engine = f.open();
    let id = engine
        .install(&plan, &build, valid, &mut keep_going)
        .unwrap();

    let result = engine.rollback(id, &mut |event| {
        if matches!(
            event,
            InstallEvent::Bytes {
                phase: "checking",
                ..
            }
        ) {
            InstallControl::Cancel
        } else {
            InstallControl::Continue
        }
    });
    assert!(matches!(result, Err(InstallError::Cancelled)));
    f.installed();
    assert_eq!(
        engine.transactions().unwrap()[0].state(),
        TransactionState::Committed
    );

    engine.rollback(id, &mut keep_going).unwrap();
    f.original();
}

#[test]
fn process_crash_child() {
    let Ok(base) = std::env::var("MOOGLE_TRANSACTION_TEST_ROOT") else {
        return;
    };
    let stop = std::env::var("MOOGLE_TRANSACTION_TEST_STOP").unwrap();
    let id: InstallationId = std::env::var("MOOGLE_TRANSACTION_TEST_ID")
        .unwrap()
        .parse()
        .unwrap();
    let base = PathBuf::from(base);
    let (plan, build) = build(&base, id);
    let mut engine = FileInstaller::open(&base.join("game"), id).unwrap();
    let transaction = engine
        .install(&plan, &build, valid, &mut |event| {
            if (stop == "replace" && event == InstallEvent::AfterReplace(0))
                || (matches!(stop.as_str(), "staging" | "backup" | "installing")
                    && matches!(
                        event,
                        InstallEvent::Bytes {
                            phase,
                            completed: 1..,
                            ..
                        } if phase == stop
                    ))
            {
                std::process::exit(78);
            } // Intentionally bypass all destructors.
            InstallControl::Continue
        })
        .unwrap();
    engine
        .rollback(transaction, &mut |event| {
            if (stop == "restore" && event == InstallEvent::AfterRestore(2))
                || (stop == "restoring"
                    && matches!(
                        event,
                        InstallEvent::Bytes {
                            phase: "restoring",
                            completed: 1..,
                            ..
                        }
                    ))
            {
                std::process::exit(78);
            }
            InstallControl::Continue
        })
        .unwrap();
    panic!("crash checkpoint was not reached");
}

#[test]
fn abrupt_process_exit_releases_lock_and_recovers_partial_copy_commit_and_rollback() {
    for stop in [
        "staging",
        "backup",
        "installing",
        "replace",
        "restore",
        "restoring",
    ] {
        let f = Fixture::new();
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "installer::tests::interruptions::process_crash_child",
                "--nocapture",
            ])
            .env("MOOGLE_TRANSACTION_TEST_ROOT", f.temp.path())
            .env("MOOGLE_TRANSACTION_TEST_ID", f.installation.to_string())
            .env("MOOGLE_TRANSACTION_TEST_STOP", stop)
            .output()
            .unwrap();
        assert_eq!(
            output.status.code(),
            Some(78),
            "{}",
            String::from_utf8_lossy(&output.stdout)
        );
        let mut engine = f.open();
        engine.recover(&mut keep_going).unwrap();
        f.original();
    }
}

#[test]
fn cancellation_during_a_large_file_copy_is_bounded_and_leaves_no_game_changes() {
    let f = Fixture::new();
    let (plan, mut build) = f.build();
    let bytes = vec![42; 3 * 1024 * 1024];
    fs::write(f.temp.path().join("adapter/a.bin"), &bytes).unwrap();
    build.changes[0].new_digest = digest(&bytes);
    let result = f.open().install(&plan, &build, valid, &mut |event| {
        if matches!(
            event,
            InstallEvent::Bytes {
                phase: "staging",
                entry: 0,
                completed: 1048576,
                total: 3145728
            }
        ) {
            InstallControl::Cancel
        } else {
            InstallControl::Continue
        }
    });
    assert!(matches!(result, Err(InstallError::Cancelled)));
    f.original();
}
