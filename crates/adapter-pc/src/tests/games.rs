use moogle_domain::PatchPlan;
use moogle_formats_pc_package::{Bundle, Index};
use moogle_transaction::{FileInstaller, InstallControl, InstallEvent};
use std::fs;
use std::fs::File;
use std::io::{Cursor, Read, Seek, SeekFrom};

use super::content::Provider;
use super::fixture::{BbsFixture, DddFixture, Kh2Fixture, RecomFixture};
use super::operations::operation;
use crate::games::{BBS_GAME, KH2_GAME};
use crate::lua_backend;

#[test]
fn recom_single_pair_is_staged_installed_and_rolled_back_exactly() {
    let fixture = RecomFixture::new();
    let adapter = fixture.adapter();
    assert_eq!(adapter.packages().len(), 1);
    assert!(
        adapter
            .fingerprint()
            .starts_with("kh-re-chain-of-memories-pc-observed-")
    );
    let prepared = adapter
        .prepare(
            &fixture.plan(),
            &Provider(b"replacement voice"),
            &fixture.stage,
            &mut |_| true,
        )
        .unwrap();
    assert_eq!(prepared.build().changes.len(), 2);
    assert!(prepared.build().changes.iter().all(|change| {
        change
            .destination
            .as_path()
            .to_string_lossy()
            .contains("Recom")
    }));
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();
    drop(prepared);
    let mut installer = FileInstaller::open(&fixture.game, fixture.id).unwrap();
    installer
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/Recom.hed")).unwrap(),
        fixture.original.0
    );
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/Recom.pkg")).unwrap(),
        fixture.original.1
    );
}

#[test]
fn ddd_four_pairs_are_staged_installed_and_rolled_back_exactly() {
    let fixture = DddFixture::new();
    let adapter = fixture.adapter();
    assert_eq!(adapter.packages().len(), 4);
    assert!(
        adapter
            .fingerprint()
            .starts_with("kh-dream-drop-distance-hd-pc-observed-")
    );
    let prepared = adapter
        .prepare(
            &fixture.plan(),
            &Provider(b"replacement voice"),
            &fixture.stage,
            &mut |_| true,
        )
        .unwrap();
    assert_eq!(prepared.build().changes.len(), 2);
    assert!(prepared.build().changes.iter().all(|change| {
        change
            .destination
            .as_path()
            .to_string_lossy()
            .contains("kh3d_first")
    }));
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();
    drop(prepared);
    let mut installer = FileInstaller::open(&fixture.game, fixture.id).unwrap();
    installer
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh3d_first.hed")).unwrap(),
        fixture.original.0
    );
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh3d_first.pkg")).unwrap(),
        fixture.original.1
    );
}

#[test]
fn kh2_reads_six_pairs_installs_one_pair_and_restores_exact_originals() {
    let fixture = Kh2Fixture::new();
    let adapter = fixture.adapter();
    assert_eq!(adapter.packages().len(), 6);
    assert!(
        adapter
            .fingerprint()
            .starts_with("kh2-final-mix-pc-observed-")
    );
    let prepared = adapter
        .prepare(
            &fixture.plan(),
            &Provider(b"replacement voice"),
            &fixture.stage,
            &mut |_| true,
        )
        .unwrap();
    assert_eq!(prepared.build().changes.len(), 2);
    assert!(prepared.build().changes.iter().all(|change| {
        change
            .destination
            .as_path()
            .to_string_lossy()
            .contains("kh2_first")
    }));
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();
    drop(prepared);
    let mut installer = FileInstaller::open(&fixture.game, fixture.id).unwrap();
    installer
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    fixture.assert_original();
}

#[test]
fn bbs_arc_is_staged_installed_verified_and_rolled_back() {
    let fixture = BbsFixture::new();
    let adapter = fixture.adapter();
    assert_eq!(adapter.packages().len(), 4);
    assert!(
        adapter
            .fingerprint()
            .starts_with("kh-birth-by-sleep-final-mix-pc-observed-")
    );
    let prepared = adapter
        .prepare(
            &fixture.plan(),
            &Provider(b"replacement"),
            &fixture.stage,
            &mut |_| true,
        )
        .unwrap();
    assert_eq!(prepared.build().changes.len(), 2);
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();
    drop(prepared);

    let hed = fs::read(fixture.game.join("Image/dt/bbs_first.hed")).unwrap();
    let mut pkg = File::open(fixture.game.join("Image/dt/bbs_first.pkg")).unwrap();
    let index = Index::read(&mut Cursor::new(hed), pkg.metadata().unwrap().len()).unwrap();
    let bundle = Bundle::read(&mut pkg, &index.entries()[0]).unwrap();
    let mut rebuilt = Vec::new();
    bundle
        .copy_decoded_base(&mut pkg, &mut rebuilt, &mut |_, _| true)
        .unwrap();
    assert_eq!(
        moogle_formats_bbs_arc::read_entry_bounded(
            &mut Cursor::new(&rebuilt),
            rebuilt.len() as u64,
            "first.bin",
            64,
            &|| false,
        )
        .unwrap(),
        b"replacement"
    );
    assert_eq!(
        moogle_formats_bbs_arc::read_entry_bounded(
            &mut Cursor::new(&rebuilt),
            rebuilt.len() as u64,
            "keep.dat",
            64,
            &|| false,
        )
        .unwrap(),
        b"keep"
    );
    drop(pkg);

    let mut installer = FileInstaller::open(&fixture.game, fixture.id).unwrap();
    installer
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/bbs_first.hed")).unwrap(),
        fixture.original.0
    );
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/bbs_first.pkg")).unwrap(),
        fixture.original.1
    );
}

#[test]
fn bbs_lua_and_arc_share_one_recoverable_transaction() {
    let fixture = BbsFixture::new();
    let prepared = fixture
        .adapter()
        .prepare(
            &fixture.plan(),
            &Provider(b"replacement"),
            &fixture.stage,
            &mut |_| true,
        )
        .unwrap();
    let prepared = prepared
        .with_lua_backend(
            lua_backend::BackendFiles::synthetic_for(&fixture.game, BBS_GAME),
            &lua_backend::inspect_installation(
                &fixture.game,
                &[],
                BBS_GAME,
                true,
                &[],
                &[],
                &mut |_| true,
            )
            .unwrap(),
            &mut |_| true,
        )
        .unwrap();
    assert_eq!(prepared.build().changes.len(), 5);
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();
    drop(prepared);

    let config: toml::Table =
        toml::from_str(&fs::read_to_string(fixture.game.join("LuaBackend.toml")).unwrap()).unwrap();
    assert!(!config["bbs"]["scripts"].as_array().unwrap().is_empty());
    for game in ["kh1", "kh2", "recom", "kh3d"] {
        assert!(config[game]["scripts"].as_array().unwrap().is_empty());
    }

    let mut installer = FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap();
    installer
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    for name in lua_backend::OWNED_FILES {
        assert!(!fixture.game.join(name).exists());
    }
    assert!(!fixture.game.join(lua_backend::SCRIPT_DIR).exists());
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/bbs_first.hed")).unwrap(),
        fixture.original.0
    );
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/bbs_first.pkg")).unwrap(),
        fixture.original.1
    );
}

#[test]
fn kh2_complete_base_asset_is_staged_installed_and_rolled_back() {
    let fixture = Kh2Fixture::new();
    let plan = PatchPlan::new(
        fixture.id,
        vec![operation("kh2_room0.ard", b"replacement voice")],
    )
    .unwrap();
    let prepared = fixture
        .adapter()
        .prepare(
            &plan,
            &Provider(b"replacement voice"),
            &fixture.stage,
            &mut |_| true,
        )
        .unwrap();
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    let hed = fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap();
    let mut pkg = File::open(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap();
    let index = Index::read(&mut Cursor::new(hed), pkg.metadata().unwrap().len()).unwrap();
    assert_eq!(index.entries()[0].original_size, 17);
    let bundle = Bundle::read(&mut pkg, &index.entries()[0]).unwrap();
    assert_eq!(bundle.base_stored_size, 32);
    pkg.seek(SeekFrom::Start(bundle.base_offset)).unwrap();
    let mut actual = [0; 17];
    pkg.read_exact(&mut actual).unwrap();
    assert_eq!(&actual, b"replacement voice");
    drop(pkg);
    drop(prepared);

    let mut installer = FileInstaller::open(&fixture.game, fixture.id).unwrap();
    installer
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    fixture.assert_original();
}

#[test]
fn kh2_lua_and_assets_share_a_recoverable_snapshot_and_cancellation_restores_originals() {
    let fixture = Kh2Fixture::new();
    let prepared = fixture
        .adapter()
        .prepare(
            &fixture.plan(),
            &Provider(b"replacement voice"),
            &fixture.stage,
            &mut |_| true,
        )
        .unwrap();
    let prepared = prepared
        .with_lua_backend(
            lua_backend::BackendFiles::synthetic_for(&fixture.game, KH2_GAME),
            &lua_backend::inspect_installation(
                &fixture.game,
                &[],
                KH2_GAME,
                true,
                &[],
                &[],
                &mut |_| true,
            )
            .unwrap(),
            &mut |_| true,
        )
        .unwrap();
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();
    let config: toml::Table =
        toml::from_str(&fs::read_to_string(fixture.game.join("LuaBackend.toml")).unwrap()).unwrap();
    assert!(!config["kh2"]["scripts"].as_array().unwrap().is_empty());
    assert!(config["kh1"]["scripts"].as_array().unwrap().is_empty());
    let mut installer = FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap();
    installer
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    for name in lua_backend::OWNED_FILES {
        assert!(!fixture.game.join(name).exists());
    }
    assert!(!fixture.game.join(lua_backend::SCRIPT_DIR).exists());
    fixture.assert_original();

    let prepared = fixture
        .adapter()
        .prepare(
            &fixture.plan(),
            &Provider(b"replacement voice"),
            &fixture.stage,
            &mut |_| true,
        )
        .unwrap();
    assert!(
        prepared
            .install(&mut |_| true, &mut |event| {
                if event == InstallEvent::AfterReplace(0) {
                    InstallControl::Cancel
                } else {
                    InstallControl::Continue
                }
            })
            .is_err()
    );
    fixture.assert_original();
}
