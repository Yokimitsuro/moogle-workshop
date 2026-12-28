use moogle_adapter_kh1_pc::{BBS_GAME, DDD_GAME, RECOM_GAME};
use moogle_formats_pc_package::{Bundle, Index};
use moogle_transaction::FileInstaller;
use std::fs;
use std::io::Cursor;

use super::fixture::Fixture;
use crate::play::status::status;

#[test]
fn bbs_play_restores_a_shared_snapshot_and_rejects_a_wrong_game_profile() {
    let mut f = Fixture::new();
    f.add("voice.mod", "remastered/room0.ard/voice.bin", "");
    f.apply().unwrap();
    crate::play::launch::prepare_for_play(
        &f.library,
        None,
        "kh-birth-by-sleep-final-mix",
        &f.root,
        &f.stage,
        &f.job,
        &mut || Ok(()),
    )
    .unwrap();
    assert!(status(&f.root).unwrap().transactions.is_empty());
    f.original();
    assert!(
        crate::play::launch::prepare_for_play(
            &f.library,
            Some(f.profile),
            "kh-birth-by-sleep-final-mix",
            &f.root,
            &f.stage,
            &f.job,
            &mut || Ok(())
        )
        .is_err()
    );
}

#[test]
fn bbs_play_routes_empty_and_lua_profiles_through_the_bbs_adapter() {
    let mut f = Fixture::new_bbs();
    crate::play::launch::prepare_for_play(
        &f.library,
        Some(f.profile),
        BBS_GAME,
        &f.root,
        &f.stage,
        &f.job,
        &mut || Ok(()),
    )
    .unwrap();
    f.add("script.mod", "scripts/runtime.lua", "");
    let error = crate::play::launch::prepare_for_play(
        &f.library,
        Some(f.profile),
        BBS_GAME,
        &f.root,
        &f.stage,
        &f.job,
        &mut || Ok(()),
    )
    .unwrap_err();
    assert_eq!(error, "Lua runtime consent required");
    f.original();
    assert!(FileInstaller::open_existing(&f.root).unwrap().is_none());
}

#[test]
fn recom_play_applies_a_direct_profile_and_no_profile_restores_it() {
    let mut f = Fixture::new_recom();
    f.add("recom.voice.mod", "remastered/room0.ard/voice.bin", "");
    crate::play::launch::prepare_for_play(
        &f.library,
        Some(f.profile),
        RECOM_GAME,
        &f.root,
        &f.stage,
        &f.job,
        &mut || Ok(()),
    )
    .unwrap();
    let installed = status(&f.root).unwrap();
    assert_eq!(installed.transactions.len(), 1);
    assert!(installed.transactions[0].files.iter().all(|path| {
        let path = path.replace('\\', "/").to_ascii_lowercase();
        path == "image/dt/recom.hed" || path == "image/dt/recom.pkg"
    }));
    crate::play::launch::prepare_for_play(
        &f.library,
        None,
        RECOM_GAME,
        &f.root,
        &f.stage,
        &f.job,
        &mut || Ok(()),
    )
    .unwrap();
    f.original();
    assert!(status(&f.root).unwrap().transactions.is_empty());
}

#[test]
fn bbs_play_applies_an_arc_profile_and_no_profile_restores_it() {
    let mut f = Fixture::new_bbs();
    f.add_bbs_arc();
    crate::play::launch::prepare_for_play(
        &f.library,
        Some(f.profile),
        BBS_GAME,
        &f.root,
        &f.stage,
        &f.job,
        &mut || Ok(()),
    )
    .unwrap();
    let installed = status(&f.root).unwrap();
    assert_eq!(installed.transactions.len(), 1);
    assert!(installed.transactions[0].files.iter().all(|path| {
        let path = path.replace('\\', "/").to_ascii_lowercase();
        path == "image/dt/bbs_first.hed" || path == "image/dt/bbs_first.pkg"
    }));
    let hed = fs::read(f.root.join("Image/dt/bbs_first.hed")).unwrap();
    let mut pkg = fs::File::open(f.root.join("Image/dt/bbs_first.pkg")).unwrap();
    let index = Index::read(&mut Cursor::new(hed), pkg.metadata().unwrap().len()).unwrap();
    let bundle = Bundle::read(&mut pkg, &index.entries()[0]).unwrap();
    let mut arc = Vec::new();
    bundle
        .copy_decoded_base(&mut pkg, &mut arc, &mut |_, _| true)
        .unwrap();
    assert_eq!(
        moogle_formats_bbs_arc::read_entry_bounded(
            &mut Cursor::new(&arc),
            arc.len() as u64,
            "first.bin",
            64,
            &|| false,
        )
        .unwrap(),
        b"replacement"
    );
    drop(pkg);
    crate::play::launch::prepare_for_play(
        &f.library,
        None,
        BBS_GAME,
        &f.root,
        &f.stage,
        &f.job,
        &mut || Ok(()),
    )
    .unwrap();
    f.original();
    assert!(status(&f.root).unwrap().transactions.is_empty());
}

#[test]
fn ddd_play_applies_a_direct_profile_and_no_profile_restores_it() {
    let mut f = Fixture::new_ddd();
    f.add("ddd.voice.mod", "remastered/room0.ard/voice.bin", "");
    crate::play::launch::prepare_for_play(
        &f.library,
        Some(f.profile),
        DDD_GAME,
        &f.root,
        &f.stage,
        &f.job,
        &mut || Ok(()),
    )
    .unwrap();
    let installed = status(&f.root).unwrap();
    assert_eq!(installed.transactions.len(), 1);
    assert!(installed.transactions[0].files.iter().all(|path| {
        let path = path.replace('\\', "/").to_ascii_lowercase();
        path == "image/dt/kh3d_first.hed" || path == "image/dt/kh3d_first.pkg"
    }));
    crate::play::launch::prepare_for_play(
        &f.library,
        None,
        DDD_GAME,
        &f.root,
        &f.stage,
        &f.job,
        &mut || Ok(()),
    )
    .unwrap();
    f.original();
    assert!(status(&f.root).unwrap().transactions.is_empty());
}
