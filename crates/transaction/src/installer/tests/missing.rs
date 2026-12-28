//! Installed files that somebody removed or renamed.

use super::*;

/// Installs over `tool/a.bin`, then renames its folder as a player could do.
fn with_renamed_folder() -> (Fixture, TransactionId) {
    let f = Fixture::new();
    fs::create_dir(f.game().join("tool")).unwrap();
    fs::rename(f.game().join("a.bin"), f.game().join("tool/a.bin")).unwrap();
    let (plan, mut build) = f.build();
    build.changes[0].destination = relative("tool/a.bin");
    build.changes[2].destination = relative("tool/data/c.bin");
    let id = f
        .open()
        .install(&plan, &build, valid, &mut keep_going)
        .unwrap();
    fs::rename(f.game().join("tool"), f.game().join("renamed")).unwrap();
    (f, id)
}

fn assert_restored_beside_the_renamed_folder(f: &Fixture) {
    let read = |name: &str| fs::read(f.game().join(name)).unwrap();
    assert_eq!(read("tool/a.bin"), b"original-a");
    assert_eq!(read("b.bin"), b"original-b");
    assert!(!f.game().join("tool/data").exists());
    assert_eq!(read("renamed/a.bin"), b"modified-a");
    assert_eq!(read("renamed/data/c.bin"), b"modified-c");
}

#[test]
fn rollback_puts_back_originals_whose_folder_was_renamed() {
    let (f, id) = with_renamed_folder();
    let mut engine = f.open();
    assert!(engine.estimated_rollback_work(id).unwrap().1 > 0);
    engine.rollback(id, &mut keep_going).unwrap();
    assert_restored_beside_the_renamed_folder(&f);
}

#[test]
fn restoring_missing_files_resumes_after_an_interruption_at_every_step() {
    let mut checkpoints = 0;
    let (f, id) = with_renamed_folder();
    f.open()
        .rollback(id, &mut |_| {
            checkpoints += 1;
            InstallControl::Continue
        })
        .unwrap();
    for stop in 0..checkpoints {
        let (f, id) = with_renamed_folder();
        let mut engine = f.open();
        let mut seen = 0;
        let _ = catch_unwind(AssertUnwindSafe(|| {
            engine.rollback(id, &mut |_| {
                assert!(seen != stop, "synthetic process interruption");
                seen += 1;
                InstallControl::Continue
            })
        }));
        drop(engine);
        let mut engine = f.open();
        engine.recover(&mut keep_going).unwrap();
        engine.rollback(id, &mut keep_going).unwrap();
        assert_restored_beside_the_renamed_folder(&f);
    }
}

#[test]
fn restoring_missing_files_never_overwrites_one_that_appears_meanwhile() {
    let (f, id) = with_renamed_folder();
    let mut engine = f.open();
    let result = engine.rollback(id, &mut |event| {
        if event == InstallEvent::BeforeRestore(0) {
            fs::create_dir(f.game().join("tool")).unwrap();
            fs::write(f.game().join("tool/a.bin"), b"external-edit").unwrap();
        }
        InstallControl::Continue
    });
    assert!(matches!(result, Err(InstallError::Changed(_))));
    assert_eq!(
        fs::read(f.game().join("tool/a.bin")).unwrap(),
        b"external-edit"
    );
    // The backup survives, so removing the unknown file lets recovery finish.
    fs::remove_file(f.game().join("tool/a.bin")).unwrap();
    engine.recover(&mut keep_going).unwrap();
    assert_restored_beside_the_renamed_folder(&f);
}
