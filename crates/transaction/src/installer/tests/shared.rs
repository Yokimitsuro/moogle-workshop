//! Files that other programs also write.

use super::*;

/// `b.bin` stands for the settings and `c.bin` for an added runtime file.
fn shared_like_a_loader(path: &str) -> Option<SharedFile> {
    match path {
        "b.bin" => Some(SharedFile::Settings),
        "c.bin" => Some(SharedFile::Runtime),
        _ => None,
    }
}

fn open_with_shared_files(f: &Fixture) -> FileInstaller {
    let mut engine = f.open();
    engine.set_shared_files(shared_like_a_loader);
    engine
}

/// Another mod manager rewrote the settings after the commit.
fn with_settings_of_another_program() -> (Fixture, TransactionId) {
    let f = Fixture::new();
    let (plan, build) = f.build();
    let id = f
        .open()
        .install(&plan, &build, valid, &mut keep_going)
        .unwrap();
    fs::write(f.game().join("b.bin"), b"other-manager").unwrap();
    (f, id)
}

fn assert_restored_around_the_other_program(f: &Fixture) {
    let read = |name: &str| fs::read(f.game().join(name)).unwrap();
    assert_eq!(read("a.bin"), b"original-a");
    assert_eq!(read("b.bin"), b"other-manager");
    // Removing the runtime would break the other program.
    assert_eq!(read("c.bin"), b"modified-c");
}

#[test]
fn settings_rewritten_by_another_program_do_not_block_restoration() {
    let (f, id) = with_settings_of_another_program();
    // Without the declaration the strict rule still applies to every file.
    let mut strict = f.open();
    assert!(matches!(
        strict.rollback(id, &mut keep_going),
        Err(InstallError::Changed(path)) if path.ends_with("b.bin")
    ));
    assert!(strict.inspect_committed(id, &mut keep_going).is_err());
    drop(strict);

    let mut engine = open_with_shared_files(&f);
    let inspection = engine.inspect_committed(id, &mut keep_going).unwrap();
    assert!(!inspection.intact);
    assert_eq!(
        inspection
            .files
            .iter()
            .map(|file| file.kept)
            .collect::<Vec<_>>(),
        [false, true, true]
    );
    engine.rollback(id, &mut keep_going).unwrap();
    assert_restored_around_the_other_program(&f);

    // The kept files are the new originals of the next installation.
    engine.prune_rolled_back().unwrap();
    let (plan, mut build) = f.build();
    build.changes[1].original_digest = Some(digest(b"other-manager"));
    build.changes[2].original_digest = Some(digest(b"modified-c"));
    let id = engine
        .install(&plan, &build, valid, &mut keep_going)
        .unwrap();
    let inspection = engine.inspect_committed(id, &mut keep_going).unwrap();
    assert!(inspection.intact && inspection.files.iter().all(|file| !file.kept));
    engine.rollback(id, &mut keep_going).unwrap();
    assert_restored_around_the_other_program(&f);
}

#[test]
fn shared_files_are_restored_normally_when_no_other_program_wrote_them() {
    let f = Fixture::new();
    let (plan, build) = f.build();
    let mut engine = open_with_shared_files(&f);
    let id = engine
        .install(&plan, &build, valid, &mut keep_going)
        .unwrap();
    engine.rollback(id, &mut keep_going).unwrap();
    f.original();

    // A missing shared file is not a takeover: its original comes back.
    engine.prune_rolled_back().unwrap();
    let id = engine
        .install(&plan, &build, valid, &mut keep_going)
        .unwrap();
    fs::remove_file(f.game().join("b.bin")).unwrap();
    assert!(engine.estimated_verify_work(id).is_ok());
    let inspection = engine.inspect_committed(id, &mut keep_going).unwrap();
    assert!(!inspection.intact && inspection.files.iter().all(|file| !file.kept));
    engine.rollback(id, &mut keep_going).unwrap();
    f.original();
}

#[test]
fn game_files_stay_strict_beside_settings_of_another_program() {
    let (f, id) = with_settings_of_another_program();
    fs::write(f.game().join("a.bin"), b"external-edit").unwrap();
    let mut engine = open_with_shared_files(&f);
    assert!(matches!(
        engine.inspect_committed(id, &mut keep_going),
        Err(InstallError::Changed(path)) if path.ends_with("a.bin")
    ));
    assert!(matches!(
        engine.rollback(id, &mut keep_going),
        Err(InstallError::Changed(path)) if path.ends_with("a.bin")
    ));
    assert_eq!(fs::read(f.game().join("a.bin")).unwrap(), b"external-edit");
    assert_eq!(fs::read(f.game().join("c.bin")).unwrap(), b"modified-c");
}

#[test]
fn keeping_another_programs_settings_resumes_after_an_interruption_at_every_step() {
    let mut checkpoints = 0;
    let (f, id) = with_settings_of_another_program();
    open_with_shared_files(&f)
        .rollback(id, &mut |_| {
            checkpoints += 1;
            InstallControl::Continue
        })
        .unwrap();
    for stop in 0..checkpoints {
        let (f, id) = with_settings_of_another_program();
        let mut engine = open_with_shared_files(&f);
        let mut seen = 0;
        let _ = catch_unwind(AssertUnwindSafe(|| {
            engine.rollback(id, &mut |_| {
                assert!(seen != stop, "synthetic process interruption");
                seen += 1;
                InstallControl::Continue
            })
        }));
        drop(engine);
        let mut engine = open_with_shared_files(&f);
        engine.recover(&mut keep_going).unwrap();
        engine.rollback(id, &mut keep_going).unwrap();
        assert_restored_around_the_other_program(&f);
    }
}

#[test]
fn another_program_can_write_the_settings_at_any_point_of_a_restoration() {
    let install = || {
        let f = Fixture::new();
        let (plan, build) = f.build();
        let id = f
            .open()
            .install(&plan, &build, valid, &mut keep_going)
            .unwrap();
        (f, id)
    };
    let mut checkpoints = 0;
    let (f, id) = install();
    open_with_shared_files(&f)
        .rollback(id, &mut |_| {
            checkpoints += 1;
            InstallControl::Continue
        })
        .unwrap();
    for write in 0..checkpoints {
        let (f, id) = install();
        let mut engine = open_with_shared_files(&f);
        let mut seen = 0;
        let result = engine.rollback(id, &mut |_| {
            if seen == write {
                // Windows refuses this while the engine reads the file.
                let _ = fs::write(f.game().join("b.bin"), b"other-manager");
            }
            seen += 1;
            InstallControl::Continue
        });
        let written = fs::read(f.game().join("b.bin")).ok().as_deref() == Some(b"other-manager");
        if result.is_err() {
            assert!(written, "checkpoint {write}: {result:?}");
            engine.recover(&mut keep_going).unwrap();
            engine.rollback(id, &mut keep_going).unwrap();
        }
        assert_eq!(fs::read(f.game().join("a.bin")).unwrap(), b"original-a");
        let settings = fs::read(f.game().join("b.bin")).unwrap();
        assert!(
            settings == b"other-manager" || (!written && settings == b"original-b"),
            "checkpoint {write}: {:?}",
            String::from_utf8_lossy(&settings)
        );
        assert!(
            engine
                .transactions()
                .unwrap()
                .iter()
                .all(|journal| journal.state() == TransactionState::RolledBack)
        );
    }
}
