use moogle_library::ModLibrary;
use moogle_mod_package::{ModPackage, PackageLimits};
use moogle_transaction::{FileInstaller, InstallControl, TransactionState};
use std::fs;

use super::fixture::Fixture;
use crate::play::apply::apply;
use crate::play::restore::restore_originals;
use crate::play::status::{ensure_launchable, status};

#[test]
fn interrupted_commit_blocks_launch_and_recovers_without_the_profile() {
    let mut f = Fixture::new();
    f.add("voice.mod", "remastered/room0.ard/voice.bin", "");
    let mut checks = 0;
    let stopped = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _ = apply(
            &f.library,
            f.profile,
            &f.root,
            "dt",
            &f.stage,
            &f.job,
            &mut || {
                checks += 1;
                if checks == 4 {
                    panic!("synthetic crash between pair replacements");
                }
                Ok(())
            },
        );
    }));
    assert!(stopped.is_err());
    assert!(ensure_launchable(&f.root).is_err());
    f.library = ModLibrary::default();
    restore_originals(&f.root, &mut |_| InstallControl::Continue).unwrap();
    ensure_launchable(&f.root).unwrap();
    f.original();
}

#[test]
fn game_start_during_commit_rolls_back_and_reports_non_cancellable_restore() {
    let mut f = Fixture::new();
    f.add("voice.mod", "remastered/room0.ard/voice.bin", "");
    let mut checks = 0;
    let error = apply(
        &f.library,
        f.profile,
        &f.root,
        "dt",
        &f.stage,
        &f.job,
        &mut || {
            checks += 1;
            if checks == 4 {
                Err("Game started".into())
            } else {
                Ok(())
            }
        },
    )
    .unwrap_err();
    assert!(error.contains("Game started"));
    assert!(!f.job.progress.lock().unwrap().cancellable);
    f.original();
    assert!(status(&f.root).unwrap().transactions.is_empty());
}

#[test]
fn desktop_profile_pipeline_applies_and_restores_kh2_direct_replacements() {
    let mut fixture = Fixture::new_kh2();
    fixture.add("kh2.voice.mod", "remastered/room0.ard/voice.bin", "");
    fixture.apply().unwrap();
    let status = status(&fixture.root).unwrap();
    assert_eq!(status.transactions.len(), 1);
    assert_eq!(status.transactions[0].state, TransactionState::Committed);
    assert!(
        status.transactions[0]
            .files
            .iter()
            .all(|path| path.replace('\\', "/").contains("Image/dt/kh2_first."))
    );
    restore_originals(&fixture.root, &mut |_| InstallControl::Continue).unwrap();
    fixture.original();
}

#[test]
fn desktop_profile_pipeline_applies_restores_and_reuses_persisted_identity() {
    let mut f = Fixture::new();
    f.add("voice.mod", "remastered/room0.ard/voice.bin", "");
    f.apply().unwrap();
    let first = status(&f.root).unwrap();
    assert_eq!(first.transactions.len(), 1);
    assert_eq!(first.transactions[0].state, TransactionState::Committed);
    assert_eq!(first.transactions[0].files.len(), 2);
    ensure_launchable(&f.root).unwrap();
    f.apply().unwrap();
    assert_eq!(
        status(&f.root).unwrap().transactions[0].id,
        first.transactions[0].id
    );
    let id = FileInstaller::open_existing(&f.root)
        .unwrap()
        .unwrap()
        .installation_id();
    restore_originals(&f.root, &mut |_| InstallControl::Continue).unwrap();
    f.original();
    assert!(status(&f.root).unwrap().transactions.is_empty());
    f.apply().unwrap();
    assert_eq!(
        FileInstaller::open_existing(&f.root)
            .unwrap()
            .unwrap()
            .installation_id(),
        id
    );
    // Recovery does not need a profile or the source packages.
    f.library = ModLibrary::default();
    restore_originals(&f.root, &mut |_| InstallControl::Continue).unwrap();
    f.original();
}

#[test]
fn changed_game_process_before_commit_leaves_originals_and_no_journal() {
    let mut f = Fixture::new();
    f.add("voice.mod", "remastered/room0.ard/voice.bin", "");
    assert!(
        apply(
            &f.library,
            f.profile,
            &f.root,
            "dt",
            &f.stage,
            &f.job,
            &mut || Err("Game started".into())
        )
        .unwrap_err()
        .contains("Game started")
    );
    f.original();
    assert!(FileInstaller::open_existing(&f.root).unwrap().is_none());
}

#[test]
fn cancellation_and_variant_restrictions_block_writes() {
    for restriction in ["stores = [\"steam\"]", "builds = [\"wrong-build\"]", ""] {
        let mut f = Fixture::new();
        f.add("voice.mod", "remastered/room0.ard/voice.bin", restriction);
        if restriction.is_empty() {
            assert!(f.job.request_cancellation());
        }
        assert!(f.apply().is_err());
        f.original();
        assert!(FileInstaller::open_existing(&f.root).unwrap().is_none());
        assert_eq!(fs::read_dir(&f.stage).unwrap().count(), 0);
    }
}

#[test]
fn cancellation_during_package_verification_has_in_payload_checkpoints() {
    let mut f = Fixture::new();
    f.add("voice.mod", "remastered/room0.ard/voice.bin", "");
    let package = ModPackage::open(&f.library.packages[0].path, &PackageLimits::default()).unwrap();
    let mut calls = 0;
    assert!(
        package
            .verify_all_cancellable(&mut |_, _| {
                calls += 1;
                calls < 2
            })
            .is_err()
    );
    assert_eq!(calls, 2); // first checkpoint, then inside the payload writer
    f.original();
}

#[test]
fn unchanged_profile_is_verified_but_not_rebuilt_and_external_edits_block_reuse() {
    let mut f = Fixture::new();
    f.add("voice.mod", "remastered/room0.ard/voice.bin", "");
    f.apply().unwrap();
    let before = status(&f.root).unwrap().transactions[0].id;
    f.library.rename_profile(f.profile, "Renamed").unwrap();
    f.apply().unwrap();
    assert_eq!(status(&f.root).unwrap().transactions[0].id, before);
    let path = f.root.join("Image/dt/kh1_first.pkg");
    fs::write(&path, b"external change").unwrap();
    assert!(f.apply().is_err());
    assert_eq!(fs::read(path).unwrap(), b"external change");
}

#[test]
fn changed_profile_is_reconciled_and_disabling_all_mods_restores_originals() {
    let mut f = Fixture::new();
    f.add("voice.mod", "remastered/room0.ard/voice.bin", "");
    f.apply().unwrap();
    let before = status(&f.root).unwrap().transactions[0].id;
    f.add("other.mod", "remastered/room1.ard/voice.bin", "");
    f.apply().unwrap();
    assert_ne!(status(&f.root).unwrap().transactions[0].id, before);
    let profile = f
        .library
        .profiles
        .iter_mut()
        .find(|p| p.id == f.profile)
        .unwrap();
    for item in &mut profile.mods {
        item.enabled = false;
    }
    f.apply().unwrap();
    f.original();
    assert!(status(&f.root).unwrap().transactions.is_empty());
    assert!(
        FileInstaller::open_existing(&f.root)
            .unwrap()
            .unwrap()
            .transactions()
            .unwrap()
            .is_empty()
    );
}

#[test]
fn unsupported_switch_leaves_the_previous_snapshot_untouched() {
    let mut f = Fixture::new();
    f.add("voice.mod", "remastered/room0.ard/voice.bin", "");
    f.apply().unwrap();
    let before = status(&f.root).unwrap().transactions[0].id;
    let bytes = fs::read(f.root.join("Image/dt/kh1_first.pkg")).unwrap();
    f.add("script.mod", "scripts/runtime.lua", "");
    assert!(f.apply().is_err());
    assert_eq!(status(&f.root).unwrap().transactions[0].id, before);
    assert_eq!(
        fs::read(f.root.join("Image/dt/kh1_first.pkg")).unwrap(),
        bytes
    );
}

#[test]
fn cancellation_during_a_switch_preserves_the_previous_snapshot_and_can_retry() {
    let mut f = Fixture::new();
    f.add("voice.mod", "remastered/room0.ard/voice.bin", "");
    f.apply().unwrap();
    f.add("other.mod", "remastered/room1.ard/voice.bin", "");
    // The application uses a new job for each launch; here the same one is reused.
    f.job.reopen_cancellation();
    assert!(
        apply(
            &f.library,
            f.profile,
            &f.root,
            "dt",
            &f.stage,
            &f.job,
            &mut || {
                assert!(f.job.request_cancellation());
                Ok(())
            }
        )
        .is_err()
    );
    let installer = FileInstaller::open_existing(&f.root).unwrap().unwrap();
    let installed = installer.transactions().unwrap();
    assert_eq!(installed.len(), 1);
    assert_eq!(installed[0].state(), TransactionState::Committed);
    installer
        .verify_committed(installed[0].id, &mut |_| InstallControl::Continue)
        .unwrap();
    drop(installed);
    drop(installer);

    f.job.reopen_cancellation();
    f.apply().unwrap();
    assert_eq!(status(&f.root).unwrap().transactions.len(), 1);
    restore_originals(&f.root, &mut |_| InstallControl::Continue).unwrap();
    f.original();
}
