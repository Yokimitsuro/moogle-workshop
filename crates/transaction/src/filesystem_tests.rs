use super::*;
use crate::{Digest, InstallPath, StagedChange};
use sha2::{Digest as _, Sha256};
use std::panic::{AssertUnwindSafe, catch_unwind};

fn digest(bytes: &[u8]) -> Digest {
    Digest::new(Sha256::digest(bytes).into())
}
fn keep_going(_: InstallEvent) -> InstallControl {
    InstallControl::Continue
}
fn valid(_: &StagedBuild) -> Result<(), InstallError> {
    Ok(())
}

struct Fixture {
    temp: tempfile::TempDir,
    installation: InstallationId,
}
impl Fixture {
    fn new() -> Self {
        let temp = tempfile::tempdir().unwrap();
        fs::create_dir(temp.path().join("game")).unwrap();
        fs::create_dir(temp.path().join("adapter")).unwrap();
        fs::write(temp.path().join("game/a.bin"), b"original-a").unwrap();
        fs::write(temp.path().join("game/b.bin"), b"original-b").unwrap();
        for (name, bytes) in [
            ("a", b"modified-a"),
            ("b", b"modified-b"),
            ("c", b"modified-c"),
        ] {
            fs::write(temp.path().join(format!("adapter/{name}.bin")), bytes).unwrap();
        }
        Self {
            temp,
            installation: InstallationId::new(),
        }
    }
    fn game(&self) -> PathBuf {
        self.temp.path().join("game")
    }
    fn open(&self) -> FileInstaller {
        FileInstaller::open(&self.game(), self.installation).unwrap()
    }
    fn build(&self) -> (PatchPlan, StagedBuild) {
        build(self.temp.path(), self.installation)
    }
    fn original(&self) {
        assert_eq!(fs::read(self.game().join("a.bin")).unwrap(), b"original-a");
        assert_eq!(fs::read(self.game().join("b.bin")).unwrap(), b"original-b");
        assert!(!self.game().join("c.bin").exists());
        // A crashed copy must never leave temporary files beside game content.
        for entry in fs::read_dir(self.game()).unwrap() {
            let name = entry.unwrap().file_name();
            assert!(
                [
                    "a.bin",
                    "b.bin",
                    WORKSPACE,
                    TOOLS_WORKSPACE,
                    ASSETS_WORKSPACE,
                ]
                .iter()
                .any(|expected| name == *expected)
            );
        }
    }
    fn installed(&self) {
        for name in ["a", "b", "c"] {
            assert_eq!(
                fs::read(self.game().join(format!("{name}.bin"))).unwrap(),
                format!("modified-{name}").as_bytes()
            );
        }
    }
}

#[test]
fn committed_transaction_can_move_between_scopes_and_roll_back_there() {
    let f = Fixture::new();
    let (plan, build) = f.build();
    let mut profiles = f.open();
    let transaction = profiles
        .install(&plan, &build, valid, &mut keep_going)
        .unwrap();
    f.installed();

    let mut tools = FileInstaller::open_scoped(
        &f.game(),
        profiles.installation_id(),
        InstallerScope::ExternalTools,
    )
    .unwrap();
    profiles
        .transfer_transaction_to(transaction, &mut tools)
        .unwrap();
    assert!(profiles.transactions().unwrap().is_empty());
    assert_eq!(tools.transactions().unwrap().len(), 1);

    tools.rollback(transaction, &mut keep_going).unwrap();
    f.original();
}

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
    let discarded = engine
        .workspace
        .join(format!("{}{}", FileInstaller::DISCARD_PREFIX, id));
    fs::rename(engine.directory(id), &discarded).unwrap();

    assert!(engine.transactions().unwrap().is_empty());
    assert_eq!(engine.prune_rolled_back().unwrap(), 0);
    assert!(!discarded.exists());
    f.original();
}

fn build(base: &Path, installation: InstallationId) -> (PatchPlan, StagedBuild) {
    let plan = PatchPlan::new(installation, vec![]).unwrap();
    let changes = ["a", "b", "c"]
        .iter()
        .map(|name| StagedChange {
            destination: relative(format!("{name}.bin")),
            staged_path: relative(format!("{name}.bin")),
            new_digest: digest(format!("modified-{name}").as_bytes()),
            original_digest: (*name != "c").then(|| digest(format!("original-{name}").as_bytes())),
        })
        .collect();
    let build = StagedBuild {
        plan_id: plan.id(),
        staging_root: base.join("adapter"),
        changes,
    };
    (plan, build)
}

#[test]
fn added_parent_directories_recover_at_every_observed_checkpoint() {
    let make = |f: &Fixture| {
        let (plan, mut build) = f.build();
        build.changes[2].destination = relative("owned/scripts/profile.lua".into());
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
        build.changes[2].destination = relative("scripts/profile.lua".into());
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
    build.changes[0].destination = relative("absent/original.bin".into());
    assert!(
        f.open()
            .install(&plan, &build, valid, &mut keep_going)
            .is_err()
    );
    f.original();
}

#[test]
fn selection_receipts_survive_reopen_and_never_bypass_file_verification() {
    let f = Fixture::new();
    let (plan, build) = f.build();
    let mut engine = f.open();
    let id = engine
        .install(&plan, &build, valid, &mut keep_going)
        .unwrap();
    let key = digest(b"selection");
    engine.remember_selection(id, key).unwrap();
    drop(engine);
    let mut engine = f.open();
    assert_eq!(engine.transactions().unwrap()[0].selection_key, Some(key));
    engine.verify_committed(id, &mut keep_going).unwrap();
    fs::write(f.game().join("a.bin"), b"outside edit").unwrap();
    assert!(engine.verify_committed(id, &mut keep_going).is_err());
    // Restore known installed bytes in the synthetic fixture, then exercise rollback.
    fs::write(f.game().join("a.bin"), b"modified-a").unwrap();
    engine.rollback(id, &mut keep_going).unwrap();
    assert!(engine.remember_selection(id, key).is_err());
    assert!(engine.verify_committed(id, &mut keep_going).is_err());
    let mut old = serde_json::to_value(&engine.transactions().unwrap()[0]).unwrap();
    old.as_object_mut().unwrap().remove("selection_key");
    let legacy: TransactionJournal = serde_json::from_value(old).unwrap();
    assert_eq!(legacy.selection_key, None);
}

#[test]
fn installs_validated_snapshots_and_restores_originals_after_reopen() {
    let f = Fixture::new();
    let (plan, build) = f.build();
    let mut engine = f.open();
    let id = engine
        .install(
            &plan,
            &build,
            |snapshot| {
                assert!(
                    snapshot
                        .staging_root
                        .starts_with(f.game().canonicalize().unwrap())
                );
                assert_ne!(snapshot.staging_root, build.staging_root);
                assert_eq!(
                    fs::read(
                        snapshot
                            .staging_root
                            .join(snapshot.changes[0].staged_path.as_path())
                    )
                    .unwrap(),
                    b"modified-a"
                );
                Ok(())
            },
            &mut keep_going,
        )
        .unwrap();
    f.installed();
    assert_eq!(
        fs::read_dir(engine.directory(id).join("staged"))
            .unwrap()
            .count(),
        0
    );
    let (entries, rollback_bytes) = engine.estimated_rollback_work(id).unwrap();
    assert_eq!(entries, build.changes.len());
    assert!(rollback_bytes > 0);
    let (entries, verify_bytes) = engine.estimated_verify_work(id).unwrap();
    assert_eq!(entries, build.changes.len());
    assert!(verify_bytes > 0);
    let pending = engine.install(&plan, &build, valid, &mut keep_going);
    assert!(
        matches!(pending, Err(InstallError::Pending(_))),
        "{pending:?}"
    );
    drop(engine);
    let mut reopened = f.open();
    reopened.recover(&mut keep_going).unwrap(); // Committed mods are not uninstalled at startup.
    f.installed();
    reopened.rollback(id, &mut keep_going).unwrap();
    assert_eq!(reopened.estimated_rollback_work(id).unwrap(), (3, 0));
    assert!(reopened.estimated_verify_work(id).is_err());
    reopened.rollback(id, &mut keep_going).unwrap();
    f.original();
    assert_eq!(
        reopened.transactions().unwrap()[0].state(),
        TransactionState::RolledBack
    );
    let next = reopened
        .install(&plan, &build, valid, &mut keep_going)
        .unwrap();
    reopened.rollback(next, &mut keep_going).unwrap();
    f.original();
}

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

/// Installs over `tool/a.bin`, then renames its folder as a player could do.
fn with_renamed_folder() -> (Fixture, TransactionId) {
    let f = Fixture::new();
    fs::create_dir(f.game().join("tool")).unwrap();
    fs::rename(f.game().join("a.bin"), f.game().join("tool/a.bin")).unwrap();
    let (plan, mut build) = f.build();
    build.changes[0].destination = relative("tool/a.bin".into());
    build.changes[2].destination = relative("tool/data/c.bin".into());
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
                "filesystem::tests::process_crash_child",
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
fn invalid_or_modified_inputs_and_validator_failure_leave_games_untouched() {
    for mode in [
        "old",
        "new",
        "validator",
        "validator-tamper",
        "plan",
        "installation",
        "missing-replacement-parent",
        "too-many",
    ] {
        let f = Fixture::new();
        let (mut plan, mut build) = f.build();
        match mode {
            "old" => build.changes[0].original_digest = Some(digest(b"wrong")),
            "new" => build.changes[0].new_digest = digest(b"wrong"),
            "plan" => build.plan_id = crate::PlanId::new(),
            "installation" => {
                plan = PatchPlan::new(InstallationId::new(), vec![]).unwrap();
                build.plan_id = plan.id();
            }
            // Adding a new directory is supported; replacing a missing original is not.
            "missing-replacement-parent" => {
                build.changes[0].destination = relative("missing/a.bin".into())
            }
            "too-many" => build.changes = vec![build.changes[0].clone(); MAX_ENTRIES + 1],
            _ => (),
        }
        let result = f.open().install(
            &plan,
            &build,
            |snapshot| {
                if mode == "validator" {
                    return Err(InstallError::Invalid("synthetic structural failure"));
                }
                if mode == "validator-tamper" {
                    fs::write(snapshot.staging_root.join("staged/0.bin"), b"tampered")?;
                }
                Ok(())
            },
            &mut keep_going,
        );
        assert!(result.is_err(), "accepted {mode}");
        f.original();
    }
}

#[test]
fn disk_space_readonly_files_aliases_and_reserved_paths_fail_before_writes() {
    let f = Fixture::new();
    let (plan, build) = f.build();
    let mut engine = f.open();
    engine.available_override = Some(0);
    assert!(matches!(
        engine.install(&plan, &build, valid, &mut keep_going),
        Err(InstallError::Space { .. })
    ));
    assert!(engine.transactions().unwrap().is_empty());
    f.original();
    for path in [
        "CON",
        "aux.bin",
        "NUL.txt",
        "COM1.bin",
        "a.bin:stream",
        "a.bin.",
        "a.bin ",
        ".moogle-workshop-transactions/owner.json",
    ] {
        let mut bad = build.clone();
        bad.changes[2].destination = InstallPath::new(path).unwrap();
        assert!(
            engine.install(&plan, &bad, valid, &mut keep_going).is_err(),
            "accepted {path}"
        );
    }
    engine.available_override = None;
    let mut bad = build.clone();
    bad.changes.push(StagedChange {
        destination: relative("C.BIN".into()),
        ..bad.changes[2].clone()
    });
    assert!(matches!(
        engine.install(&plan, &bad, valid, &mut keep_going),
        Err(InstallError::Invalid("aliased destinations"))
    ));
    let path = f.game().join("a.bin");
    let original = fs::metadata(&path).unwrap().permissions();
    let mut readonly = original.clone();
    readonly.set_readonly(true);
    fs::set_permissions(&path, readonly).unwrap();
    assert!(
        engine
            .install(&plan, &build, valid, &mut keep_going)
            .is_err()
    );
    fs::set_permissions(path, original).unwrap();
    f.original();
}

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
    record.journal.entries[0].backup_path = Some(relative("backups/1.bin".into()));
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
    build.changes[0].destination = relative("link/victim.bin".into());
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
