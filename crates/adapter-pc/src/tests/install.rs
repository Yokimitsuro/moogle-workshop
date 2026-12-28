use moogle_domain::{InstallationId, PatchPlan};
use moogle_formats_pc_package::{Bundle, Index};
use moogle_transaction::{
    FileInstaller, InstallControl, InstallError, InstallEvent, TransactionState,
};
use std::fs;
use std::fs::File;
use std::io::{Cursor, Read, Seek, SeekFrom};

use super::content::Provider;
use super::fixture::{Fixture, fixture_pair, packages};
use super::operations::{operation, partitioned_operation};
use crate::adapter::PcAdapter;
use crate::error::Error;
use crate::games::KH1_GAME;

#[test]
fn optional_missing_target_is_skipped_without_weakening_other_validation() {
    let fixture = Fixture::new();
    let plan = PatchPlan::new_with_optional_targets(
        fixture.id,
        vec![operation("missing/optional.bin", b"unused")],
        vec![0],
    )
    .unwrap();
    fixture
        .adapter()
        .validate_plan(&plan, &mut |_| true)
        .unwrap();

    let required = PatchPlan::new(
        fixture.id,
        vec![operation("missing/required.bin", b"unused")],
    )
    .unwrap();
    assert!(matches!(
        fixture.adapter().validate_plan(&required, &mut |_| true),
        Err(Error::Missing(_))
    ));
}

#[test]
fn explicit_partition_disambiguates_install_and_rolls_back_exactly() {
    let fixture = Fixture::new();
    let first = fixture_pair("shared.bin");
    let second = fixture_pair("shared.bin");
    fs::write(fixture.game.join("Image/dt/kh1_first.hed"), &first.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh1_first.pkg"), &first.1).unwrap();
    fs::write(fixture.game.join("Image/dt/kh1_second.hed"), &second.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh1_second.pkg"), &second.1).unwrap();

    let ambiguous = PatchPlan::new(
        fixture.id,
        vec![operation("shared.bin", b"partition replacement")],
    )
    .unwrap();
    let (overlay_native, overlays) = fixture
        .adapter()
        .partition_panacea_overlays(&ambiguous, true, false, &mut |_| true)
        .unwrap();
    assert!(overlay_native.operations().is_empty());
    assert_eq!(overlays.len(), 1);
    assert!(matches!(
        fixture.adapter().validate_plan(&ambiguous, &mut |_| true),
        Err(Error::Missing(_))
    ));
    let optional_ambiguous = PatchPlan::new_with_optional_targets(
        fixture.id,
        vec![operation("shared.bin", b"partition replacement")],
        vec![0],
    )
    .unwrap();
    assert!(matches!(
        fixture
            .adapter()
            .validate_plan(&optional_ambiguous, &mut |_| true),
        Err(Error::Missing(_))
    ));

    let unknown = PatchPlan::new(
        fixture.id,
        vec![partitioned_operation(
            "kh1_unknown",
            "shared.bin",
            b"partition replacement",
        )],
    )
    .unwrap();
    assert!(matches!(
        fixture.adapter().validate_plan(&unknown, &mut |_| true),
        Err(Error::Unsupported(_))
    ));

    let plan = PatchPlan::new(
        fixture.id,
        vec![partitioned_operation(
            "kh1_second",
            "shared.bin",
            b"partition replacement",
        )],
    )
    .unwrap();
    let (overlay_native, overlays) = fixture
        .adapter()
        .partition_panacea_overlays(&plan, true, false, &mut |_| true)
        .unwrap();
    assert!(overlay_native.operations().is_empty());
    assert_eq!(overlays.len(), 1);

    let conflicting = PatchPlan::new(
        fixture.id,
        vec![
            partitioned_operation("kh1_first", "shared.bin", b"first replacement"),
            partitioned_operation("kh1_second", "shared.bin", b"second replacement"),
        ],
    )
    .unwrap();
    let (conflicting_native, conflicting_overlays) = fixture
        .adapter()
        .partition_panacea_overlays(&conflicting, true, false, &mut |_| true)
        .unwrap();
    assert_eq!(conflicting_native.operations(), conflicting.operations());
    assert!(conflicting_overlays.is_empty());

    let prepared = fixture
        .adapter()
        .prepare(
            &plan,
            &Provider(b"partition replacement"),
            &fixture.stage,
            &mut |_| true,
        )
        .unwrap();
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh1_first.pkg")).unwrap(),
        first.1
    );
    assert_ne!(
        fs::read(fixture.game.join("Image/dt/kh1_second.pkg")).unwrap(),
        second.1
    );
    drop(prepared);

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh1_first.hed")).unwrap(),
        first.0
    );
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh1_first.pkg")).unwrap(),
        first.1
    );
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh1_second.hed")).unwrap(),
        second.0
    );
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh1_second.pkg")).unwrap(),
        second.1
    );
}

#[test]
fn shared_theater_package_requires_an_explicit_case_insensitive_partition() {
    let fixture = Fixture::new();
    let original = fixture_pair("shared/movie.bin");
    fs::write(fixture.game.join("Image/dt/Theater.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/Theater.pkg"), &original.1).unwrap();

    let adapter = fixture.adapter();
    assert_eq!(adapter.packages().len(), packages(KH1_GAME).len() + 1);

    let implicit = PatchPlan::new(
        fixture.id,
        vec![operation(
            "remastered/shared/movie.bin/voice.bin",
            b"shared replacement",
        )],
    )
    .unwrap();
    assert!(matches!(
        adapter.validate_plan(&implicit, &mut |_| true),
        Err(Error::Missing(_))
    ));

    let explicit = PatchPlan::new(
        fixture.id,
        vec![partitioned_operation(
            "theater",
            "remastered/shared/movie.bin/voice.bin",
            b"shared replacement",
        )],
    )
    .unwrap();
    adapter.validate_plan(&explicit, &mut |_| true).unwrap();
    let prepared = adapter
        .prepare(
            &explicit,
            &Provider(b"shared replacement"),
            &fixture.stage,
            &mut |_| true,
        )
        .unwrap();
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_ne!(
        fs::read(fixture.game.join("Image/dt/Theater.pkg")).unwrap(),
        original.1
    );
    drop(prepared);

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/Theater.hed")).unwrap(),
        original.0
    );
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/Theater.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn incomplete_shared_theater_package_fails_before_opening_the_installation() {
    let fixture = Fixture::new();
    let (hed, _) = fixture_pair("shared/movie.bin");
    fs::write(fixture.game.join("Image/dt/Theater.hed"), hed).unwrap();

    assert!(matches!(
        PcAdapter::open(KH1_GAME, &fixture.game, "dt", fixture.id, &mut |_| true),
        Err(Error::Missing(message)) if message.contains("incomplete storage partition Theater")
    ));
}

#[test]
fn builds_installs_and_restores_only_affected_pair_without_extracting_game() {
    let f = Fixture::new();
    let adapter = f.adapter();
    let plan = f.plan(None);
    let prepared = adapter
        .prepare(
            &plan,
            &Provider(b"replacement voice"),
            &f.stage,
            &mut |_| true,
        )
        .unwrap();
    assert_eq!(prepared.build().changes.len(), 2);
    f.assert_original();
    let staged = prepared.build().staging_root.clone();
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();
    let h = fs::read(f.game.join("Image/dt/kh1_first.hed")).unwrap();
    let mut p = File::open(f.game.join("Image/dt/kh1_first.pkg")).unwrap();
    let index = Index::read(&mut Cursor::new(h), p.metadata().unwrap().len()).unwrap();
    let bundle = Bundle::read(&mut p, &index.entries()[0]).unwrap();
    assert_eq!(bundle.sections[0].storage_code, -2);
    assert_eq!(bundle.sections[0].decoded_size, 17);
    p.seek(SeekFrom::Start(bundle.sections[0].physical_offset))
        .unwrap();
    let mut actual = [0; 17];
    p.read_exact(&mut actual).unwrap();
    assert_eq!(&actual, b"replacement voice");
    drop(p);
    drop(prepared);
    assert!(!staged.exists()); // durable installer snapshot must survive this
    let mut installer = FileInstaller::open(&f.game, f.id).unwrap();
    installer
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    f.assert_original();
    assert_eq!(
        installer.transactions().unwrap()[0].state(),
        TransactionState::RolledBack
    );
}

#[test]
fn cancellation_at_every_prepare_event_removes_staging_and_preserves_originals() {
    let f = Fixture::new();
    let a = f.adapter();
    let plan = f.plan(None);
    let mut count = 0;
    drop(
        a.prepare(
            &plan,
            &Provider(b"replacement voice"),
            &f.stage,
            &mut |_| {
                count += 1;
                true
            },
        )
        .unwrap(),
    );
    for stop in 0..count {
        let mut calls = 0;
        assert!(
            a.prepare(
                &plan,
                &Provider(b"replacement voice"),
                &f.stage,
                &mut |_| {
                    let result = calls != stop;
                    calls += 1;
                    result
                }
            )
            .is_err(),
            "cancel {stop}"
        );
        assert_eq!(fs::read_dir(&f.stage).unwrap().count(), 0);
        f.assert_original();
    }
}

#[test]
fn transaction_cancellation_restores_the_package_pair() {
    let f = Fixture::new();
    let prepared = f
        .adapter()
        .prepare(
            &f.plan(None),
            &Provider(b"replacement voice"),
            &f.stage,
            &mut |_| true,
        )
        .unwrap();
    let result = prepared.install(&mut |_| true, &mut |event| {
        if event == InstallEvent::AfterReplace(0) {
            InstallControl::Cancel
        } else {
            InstallControl::Continue
        }
    });
    assert!(matches!(
        result,
        Err(Error::Install(InstallError::Cancelled))
    ));
    f.assert_original();
}

#[test]
fn interrupted_pair_commit_recovers_both_files_after_reopen() {
    let f = Fixture::new();
    let prepared = f
        .adapter()
        .prepare(
            &f.plan(None),
            &Provider(b"replacement voice"),
            &f.stage,
            &mut |_| true,
        )
        .unwrap();
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        prepared.install(&mut |_| true, &mut |event| {
            if event == InstallEvent::AfterReplace(0) {
                panic!("simulated interruption between PKG and HED");
            }
            InstallControl::Continue
        })
    }));
    assert!(result.is_err());
    drop(prepared);
    let mut installer = FileInstaller::open(&f.game, f.id).unwrap();
    installer
        .recover(&mut |_| InstallControl::Continue)
        .unwrap();
    f.assert_original();
}

#[test]
fn modified_inputs_and_staged_output_are_rejected() {
    let f = Fixture::new();
    let a = f.adapter();
    let p = f.plan(None);
    assert!(
        a.prepare(&p, &Provider(b"bad data"), &f.stage, &mut |_| true)
            .is_err()
    );
    assert_eq!(fs::read_dir(&f.stage).unwrap().count(), 0);
    let prepared = a
        .prepare(&p, &Provider(b"replacement voice"), &f.stage, &mut |_| true)
        .unwrap();
    let path = prepared
        .build
        .staging_root
        .join(prepared.build.changes[0].staged_path.as_path());
    fs::write(&path, b"tamper").unwrap();
    assert!(
        prepared
            .install(&mut |_| true, &mut |_| InstallControl::Continue)
            .is_err()
    );
    f.assert_original();
    drop(prepared);
    fs::write(&a.executable, b"changed executable").unwrap();
    assert!(
        a.prepare(&p, &Provider(b"replacement voice"), &f.stage, &mut |_| true)
            .is_err()
    );
}

#[test]
fn wrong_identity_language_aliases_and_staging_inside_game_fail_closed() {
    let f = Fixture::new();
    let a = f.adapter();
    assert!(PcAdapter::open(KH1_GAME, &f.game, "../dt", f.id, &mut |_| true).is_err());
    assert!(PcAdapter::open(KH1_GAME, &f.game, "en", f.id, &mut |_| true).is_err());
    assert!(
        a.prepare(
            &PatchPlan::new(InstallationId::new(), f.plan(None).operations().to_vec()).unwrap(),
            &Provider(b"replacement voice"),
            &f.stage,
            &mut |_| true
        )
        .is_err()
    );
    assert!(
        a.prepare(
            &f.plan(None),
            &Provider(b"replacement voice"),
            &f.game.join("Image"),
            &mut |_| true
        )
        .is_err()
    );
    let (h, p) = fixture_pair("room0.ard");
    fs::write(f.game.join("Image/dt/kh1_second.hed"), h).unwrap();
    fs::write(f.game.join("Image/dt/kh1_second.pkg"), p).unwrap();
    assert!(matches!(
        f.adapter().prepare(
            &f.plan(None),
            &Provider(b"replacement voice"),
            &f.stage,
            &mut |_| true
        ),
        Err(Error::Missing(_))
    ));
    assert_eq!(fs::read_dir(f.temp.path()).unwrap().count(), 2);
}

#[test]
fn highest_precedence_operation_is_the_only_payload_requested() {
    let f = Fixture::new();
    let plan = PatchPlan::new(
        f.id,
        vec![
            operation("remastered/room0.ard/voice.bin", b"old"),
            operation("remastered/room0.ard/voice.bin", b"replacement voice"),
        ],
    )
    .unwrap();
    assert!(
        f.adapter()
            .prepare(
                &plan,
                &Provider(b"replacement voice"),
                &f.stage,
                &mut |_| true
            )
            .is_ok()
    );
}
