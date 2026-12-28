//! Folders that the game did not have.

use super::*;

#[test]
fn added_parent_directories_recover_at_every_observed_checkpoint() {
    let make = |f: &Fixture| {
        let (plan, mut build) = f.build();
        build.changes[2].destination = relative("owned/scripts/profile.lua");
        (plan, build)
    };
    let baseline = Fixture::new();
    let (plan, build) = make(&baseline);
    let mut checkpoints = 0;
    baseline
        .open()
        .install(&plan, &build, valid, &mut |_| {
            checkpoints += 1;
            InstallControl::Continue
        })
        .unwrap();
    // Each callback may cancel normally or terminate the installer abruptly.
    for crash in [false, true] {
        for stop in 0..checkpoints {
            let f = Fixture::new();
            let (plan, build) = make(&f);
            let mut engine = f.open();
            let mut seen = 0;
            let result = catch_unwind(AssertUnwindSafe(|| {
                engine.install(&plan, &build, valid, &mut |_| {
                    let should_stop = seen == stop;
                    seen += 1;
                    assert!(!should_stop || !crash, "synthetic process interruption");
                    if should_stop {
                        InstallControl::Cancel
                    } else {
                        InstallControl::Continue
                    }
                })
            }));
            if !crash {
                assert!(result.is_ok());
            }
            drop(engine);
            let mut engine = f.open();
            engine.recover(&mut keep_going).unwrap();
            for journal in engine.transactions().unwrap() {
                if journal.state() == TransactionState::Committed {
                    engine.rollback(journal.id, &mut keep_going).unwrap();
                }
            }
            f.original(); // Also asserts that the newly created parent directories vanished.
            let id = engine
                .install(&plan, &build, valid, &mut keep_going)
                .unwrap();
            engine.rollback(id, &mut keep_going).unwrap();
            f.original();
        }
    }
}

#[test]
fn rollback_preserves_preexisting_directories_and_unrelated_new_files() {
    for preexisting in [false, true] {
        let f = Fixture::new();
        if preexisting {
            fs::create_dir(f.game().join("scripts")).unwrap();
        }
        let (plan, mut build) = f.build();
        build.changes[2].destination = relative("scripts/profile.lua");
        let mut engine = f.open();
        let id = engine
            .install(&plan, &build, valid, &mut keep_going)
            .unwrap();
        fs::write(f.game().join("scripts/unrelated.txt"), b"keep").unwrap();
        engine.rollback(id, &mut keep_going).unwrap();
        assert_eq!(
            fs::read(f.game().join("scripts/unrelated.txt")).unwrap(),
            b"keep"
        );
        assert!(!f.game().join("scripts/profile.lua").exists());
    }
}

#[test]
fn replacing_a_file_under_absent_parents_never_creates_directories() {
    let f = Fixture::new();
    let (plan, mut build) = f.build();
    build.changes[0].destination = relative("absent/original.bin");
    assert!(
        f.open()
            .install(&plan, &build, valid, &mut keep_going)
            .is_err()
    );
    f.original();
}
