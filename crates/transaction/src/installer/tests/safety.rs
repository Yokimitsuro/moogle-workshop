//! Files changed by others, damaged copies and locks.

use super::*;
use crate::installer::record::{MAX_JOURNAL, Record};
use std::time::Duration;

#[test]
fn external_changes_are_not_overwritten_and_recovery_data_is_retained() {
    let f = Fixture::new();
    let (plan, build) = f.build();
    let mut engine = f.open();
    let result = engine.install(&plan, &build, valid, &mut |event| {
        if event == InstallEvent::AfterReplace(0) {
            fs::write(f.game().join("b.bin"), b"external-edit").unwrap();
        }
        InstallControl::Continue
    });
    assert!(matches!(result, Err(InstallError::RecoveryRequired { .. })));
    assert_eq!(fs::read(f.game().join("b.bin")).unwrap(), b"external-edit");
    assert!(engine.recover(&mut keep_going).is_err());
    fs::write(f.game().join("b.bin"), b"original-b").unwrap();
    engine.recover(&mut keep_going).unwrap();
    f.original();
}

#[test]
fn corrupted_backup_prevents_any_restoration_and_corrupt_journals_block_new_work() {
    let f = Fixture::new();
    let (plan, build) = f.build();
    let mut engine = f.open();
    let id = engine
        .install(&plan, &build, valid, &mut keep_going)
        .unwrap();
    let dir = engine.directory(id);
    fs::write(dir.join("backups/1.bin"), b"corrupt").unwrap();
    assert!(engine.rollback(id, &mut keep_going).is_err());
    f.installed();
    fs::write(dir.join("backups/1.bin"), b"original-b").unwrap();
    let path = dir.join("journal.json");
    let original = fs::read(&path).unwrap();
    for bytes in [b"{".to_vec(), vec![b' '; MAX_JOURNAL as usize + 1]] {
        fs::write(&path, bytes).unwrap();
        assert!(engine.recover(&mut keep_going).is_err());
        assert!(
            engine
                .install(&plan, &build, valid, &mut keep_going)
                .is_err()
        );
        f.installed();
    }
    let mut record: Record = serde_json::from_slice(&original).unwrap();
    record.journal.entries[0].backup_path = Some(relative("backups/1.bin"));
    fs::write(&path, serde_json::to_vec(&record).unwrap()).unwrap();
    assert!(engine.rollback(id, &mut keep_going).is_err());
    fs::write(path, original).unwrap();
    engine.rollback(id, &mut keep_going).unwrap();
    f.original();
}

#[test]
fn simultaneous_status_checks_wait_for_each_other() {
    let f = Fixture::new();
    let engine = f.open();
    let game = f.game();
    std::thread::scope(|scope| {
        let checks = (0..4)
            .map(|_| {
                scope.spawn(|| FileInstaller::open_existing(&game).map(|found| found.is_some()))
            })
            .collect::<Vec<_>>();
        std::thread::sleep(Duration::from_millis(100));
        drop(engine);
        for check in checks {
            assert!(check.join().unwrap().unwrap());
        }
    });
}

#[test]
fn lock_and_identity_checks_prevent_competing_writers() {
    let f = Fixture::new();
    let engine = f.open();
    assert!(matches!(
        FileInstaller::open(&f.game(), f.installation),
        Err(InstallError::Busy)
    ));
    assert!(FileInstaller::open(&f.game(), InstallationId::new()).is_err());
    drop(engine);
    drop(f.open());
    f.original();
}

#[test]
fn symlink_or_junction_parent_is_rejected_without_touching_its_target() {
    let f = Fixture::new();
    let outside = f.temp.path().join("outside");
    fs::create_dir(&outside).unwrap();
    fs::write(outside.join("victim.bin"), b"untouched").unwrap();
    let link = f.game().join("link");
    #[cfg(unix)]
    std::os::unix::fs::symlink(&outside, &link).unwrap();
    #[cfg(windows)]
    {
        let output = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(&link)
            .arg(&outside)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    let (plan, mut build) = f.build();
    build.changes[0].destination = relative("link/victim.bin");
    build.changes[0].original_digest = Some(digest(b"untouched"));
    assert!(matches!(
        f.open().install(&plan, &build, valid, &mut keep_going),
        Err(InstallError::UnsafePath(_))
    ));
    assert_eq!(fs::read(outside.join("victim.bin")).unwrap(), b"untouched");
    #[cfg(windows)]
    fs::remove_dir(link).unwrap();
    #[cfg(unix)]
    fs::remove_file(link).unwrap();
    f.original();
}

#[cfg(windows)]
#[test]
fn sharing_violation_after_first_replacement_automatically_restores_originals() {
    use std::os::windows::fs::OpenOptionsExt;
    let f = Fixture::new();
    let (plan, build) = f.build();
    let mut guard = None;
    let result = f.open().install(&plan, &build, valid, &mut |event| {
        if event == InstallEvent::AfterReplace(0) {
            guard = Some(
                File::options()
                    .read(true)
                    .share_mode(0x1 | 0x2)
                    .open(f.game().join("b.bin"))
                    .unwrap(),
            );
        }
        InstallControl::Continue
    });
    assert!(matches!(result, Err(InstallError::Io(_))), "{result:?}");
    drop(guard);
    f.original();
    assert!(
        f.open()
            .transactions()
            .unwrap()
            .iter()
            .all(|j| j.state() == TransactionState::RolledBack)
    );
}

#[test]
fn tampered_installation_identity_in_a_journal_cannot_redirect_recovery() {
    let f = Fixture::new();
    let (plan, build) = f.build();
    let mut engine = f.open();
    let id = engine
        .install(&plan, &build, valid, &mut keep_going)
        .unwrap();
    let path = engine.directory(id).join("journal.json");
    let bytes = fs::read(&path).unwrap();
    let mut record: Record = serde_json::from_slice(&bytes).unwrap();
    record.root = f.temp.path().join("adapter");
    fs::write(&path, serde_json::to_vec(&record).unwrap()).unwrap();
    assert!(engine.rollback(id, &mut keep_going).is_err());
    f.installed();
    fs::write(&path, bytes).unwrap();
    engine.rollback(id, &mut keep_going).unwrap();
    f.original();
}
