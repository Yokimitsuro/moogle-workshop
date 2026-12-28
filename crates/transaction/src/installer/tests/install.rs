//! Installing, and what is refused before writing.

use super::*;
use crate::TransactionJournal;
use crate::disk::MAX_ENTRIES;
use moogle_domain::PlanId;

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
            "plan" => build.plan_id = PlanId::new(),
            "installation" => {
                plan = PatchPlan::new(InstallationId::new(), vec![]).unwrap();
                build.plan_id = plan.id();
            }
            // Adding a new directory is supported; replacing a missing original is not.
            "missing-replacement-parent" => {
                build.changes[0].destination = relative("missing/a.bin")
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
        destination: relative("C.BIN"),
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
