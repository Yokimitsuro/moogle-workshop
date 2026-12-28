use moogle_domain::{
    ArchiveEntryAction, ArchiveEntryRecipe, ArchiveEntrySelector, ArchiveFormat, ArchiveRecipe,
    AssetTarget, ContentRef, Digest, ModId, PatchAction, PatchOperation, PatchPlan, VirtualPath,
};
use moogle_formats_bar::{BarError, Selector as BarSelector, read_directory, read_entry_bounded};
use moogle_formats_pc_package::{Bundle, Index};
use moogle_transaction::{FileInstaller, InstallControl};
use sha2::{Digest as _, Sha256};
use std::fs;
use std::fs::File;
use std::io::Cursor;

use super::content::{MapProvider, Provider};
use super::fixture::{
    Fixture, Kh2Fixture, bar_fixture, encoded_remastered_bar_pair, model_texture_bar_fixture,
    nested_bar_fixture, packages, plaintext_bar_pair, plaintext_pair_with_bar, put,
};
use super::operations::{
    archive_operation, missing_nested_motion_set_operation, nested_archive_operation,
};
use crate::archive::rebuild::MAX_NESTED_ARCHIVE_BYTES;
use crate::archive::validate::MAX_ARCHIVE_RECIPE_DEPTH;
use crate::error::Error;
use crate::games::KH1_GAME;

#[test]
fn archive_recipe_is_staged_installed_verified_and_rolled_back() {
    let f = Fixture::new();
    let mut input_bar = bar_fixture();
    put(&mut input_bar, 12, 1);
    let original = plaintext_pair_with_bar("room0.ard", &input_bar);
    fs::write(f.game.join("Image/dt/kh1_first.hed"), &original.0).unwrap();
    fs::write(f.game.join("Image/dt/kh1_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        f.id,
        vec![archive_operation(
            "room0.ard",
            ArchiveEntrySelector::Position(1),
            b"new-two",
        )],
    )
    .unwrap();
    let prepared = f
        .adapter()
        .prepare(&plan, &Provider(b"new-two"), &f.stage, &mut |_| true)
        .unwrap();
    assert_eq!(
        fs::read(f.game.join("Image/dt/kh1_first.pkg")).unwrap(),
        original.1
    );
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    let hed = fs::read(f.game.join("Image/dt/kh1_first.hed")).unwrap();
    let mut pkg = File::open(f.game.join("Image/dt/kh1_first.pkg")).unwrap();
    let index = Index::read(&mut Cursor::new(hed), pkg.metadata().unwrap().len()).unwrap();
    let bundle = Bundle::read(&mut pkg, &index.entries()[0]).unwrap();
    let mut rebuilt = Vec::new();
    bundle
        .copy_plaintext_base(&mut pkg, &mut rebuilt, &mut |_, _| true)
        .unwrap();
    let directory = read_directory(&mut Cursor::new(&rebuilt), rebuilt.len() as u64).unwrap();
    assert_eq!(
        directory.motionset,
        moogle_formats_bar::MotionsetType::Player
    );
    for (selector, expected) in [
        (BarSelector::Position(0), b"old1".as_slice()),
        (BarSelector::Position(1), b"new-two".as_slice()),
    ] {
        let entry = &directory.entries[directory.select(selector).unwrap()];
        let start = entry.offset as usize;
        assert_eq!(&rebuilt[start..start + entry.size as usize], expected);
    }
    drop(pkg);
    drop(prepared);

    FileInstaller::open_existing(&f.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(f.game.join("Image/dt/kh1_first.hed")).unwrap(),
        original.0
    );
    assert_eq!(
        fs::read(f.game.join("Image/dt/kh1_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn original_asset_copy_is_staged_installed_and_rolled_back() {
    let fixture = Fixture::new();
    let source_pkg = fixture
        .game
        .join(format!("Image/dt/{}.pkg", packages(KH1_GAME)[1]));
    let mut source_bytes = fs::read(&source_pkg).unwrap();
    source_bytes[80..112].fill(0xc3);
    fs::write(&source_pkg, &source_bytes).unwrap();
    let destination_hed = fixture.game.join("Image/dt/kh1_first.hed");
    let destination_pkg = fixture.game.join("Image/dt/kh1_first.pkg");
    let original_hed = fs::read(&destination_hed).unwrap();
    let original_pkg = fs::read(&destination_pkg).unwrap();
    let source = AssetTarget::Path(VirtualPath::new("remastered/room1.ard/voice.bin").unwrap());
    let adapter = fixture.adapter();
    let expected = adapter.read_original_asset(&source, &mut |_| true).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![PatchOperation {
            source_mod: ModId::new("test.original-copy").unwrap(),
            target: AssetTarget::Path(VirtualPath::new("remastered/room0.ard/voice.bin").unwrap()),
            action: PatchAction::CopyOriginal(source),
        }],
    )
    .unwrap();
    let prepared = adapter
        .prepare(&plan, &Provider(b""), &fixture.stage, &mut |_| true)
        .unwrap();
    assert_eq!(fs::read(&destination_pkg).unwrap(), original_pkg);
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();
    drop(prepared);

    let installed = fixture
        .adapter()
        .read_original_asset(
            &AssetTarget::Path(VirtualPath::new("remastered/room0.ard/voice.bin").unwrap()),
            &mut |_| true,
        )
        .unwrap();
    assert_eq!(installed, expected);

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(fs::read(destination_hed).unwrap(), original_hed);
    assert_eq!(fs::read(destination_pkg).unwrap(), original_pkg);
    assert_eq!(fs::read(source_pkg).unwrap(), source_bytes);
}

#[test]
fn missing_original_asset_fails_before_staging_or_game_writes() {
    let fixture = Fixture::new();
    let plan = PatchPlan::new(
        fixture.id,
        vec![PatchOperation {
            source_mod: ModId::new("test.missing-original-copy").unwrap(),
            target: AssetTarget::Path(VirtualPath::new("remastered/room0.ard/voice.bin").unwrap()),
            action: PatchAction::CopyOriginal(AssetTarget::Path(
                VirtualPath::new("missing/original.bin").unwrap(),
            )),
        }],
    )
    .unwrap();
    assert!(matches!(
        fixture
            .adapter()
            .prepare(&plan, &Provider(b""), &fixture.stage, &mut |_| true),
        Err(Error::Missing(_))
    ));
    assert_eq!(fs::read_dir(&fixture.stage).unwrap().count(), 0);
    fixture.assert_original();
}

#[test]
fn model_and_texture_copies_are_installed_verified_and_rolled_back() {
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("kh2_room0.ard", &model_texture_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();

    let package = ModId::new("test.model-texture").unwrap();
    let content = |path: &str, bytes: &[u8]| ContentRef {
        package: package.clone(),
        path: VirtualPath::new(path).unwrap(),
        size: bytes.len() as u64,
        digest: Digest::new(Sha256::digest(bytes).into()),
    };
    let model = content("content/model", b"new-model");
    let texture = content("content/texture", b"new-texture");
    let plan = PatchPlan::new(
        fixture.id,
        vec![PatchOperation {
            source_mod: package,
            target: AssetTarget::Path(VirtualPath::new("kh2_room0.ard").unwrap()),
            action: PatchAction::Transform(ArchiveRecipe {
                format: ArchiveFormat::BarV1,
                entries: vec![
                    ArchiveEntryRecipe {
                        selector: ArchiveEntrySelector::Named {
                            kind: 4,
                            name: *b"MDL0",
                        },
                        action: ArchiveEntryAction::Replace(model),
                    },
                    ArchiveEntryRecipe {
                        selector: ArchiveEntrySelector::Named {
                            kind: 7,
                            name: *b"TEX0",
                        },
                        action: ArchiveEntryAction::Replace(texture),
                    },
                ],
            }),
        }],
    )
    .unwrap();
    let provider = MapProvider(vec![
        ("content/model".into(), b"new-model".to_vec()),
        ("content/texture".into(), b"new-texture".to_vec()),
    ]);
    let prepared = fixture
        .adapter()
        .prepare(&plan, &provider, &fixture.stage, &mut |_| true)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    let hed = fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap();
    let mut pkg = File::open(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap();
    let index = Index::read(&mut Cursor::new(hed), pkg.metadata().unwrap().len()).unwrap();
    let bundle = Bundle::read(&mut pkg, &index.entries()[0]).unwrap();
    let mut rebuilt = Vec::new();
    bundle
        .copy_plaintext_base(&mut pkg, &mut rebuilt, &mut |_, _| true)
        .unwrap();
    for (kind, name, expected) in [
        (4, *b"MDL0", b"new-model".as_slice()),
        (7, *b"TEX0", b"new-texture".as_slice()),
    ] {
        assert_eq!(
            read_entry_bounded(
                &mut Cursor::new(&rebuilt),
                rebuilt.len() as u64,
                BarSelector::Named { kind, name },
                64,
                &|| false,
            )
            .unwrap(),
            expected
        );
    }
    drop(pkg);
    drop(prepared);

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap(),
        original.0
    );
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn nested_archive_recipe_is_installed_verified_and_rolled_back() {
    let fixture = Fixture::new();
    let original = plaintext_pair_with_bar("room0.ard", &nested_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh1_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh1_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![nested_archive_operation("room0.ard", b"nested-new")],
    )
    .unwrap();
    let prepared = fixture
        .adapter()
        .prepare(&plan, &Provider(b"nested-new"), &fixture.stage, &mut |_| {
            true
        })
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh1_first.pkg")).unwrap(),
        original.1
    );
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    let hed = fs::read(fixture.game.join("Image/dt/kh1_first.hed")).unwrap();
    let mut pkg = File::open(fixture.game.join("Image/dt/kh1_first.pkg")).unwrap();
    let index = Index::read(&mut Cursor::new(hed), pkg.metadata().unwrap().len()).unwrap();
    let bundle = Bundle::read(&mut pkg, &index.entries()[0]).unwrap();
    let mut outer = Vec::new();
    bundle
        .copy_plaintext_base(&mut pkg, &mut outer, &mut |_, _| true)
        .unwrap();
    let nested = read_entry_bounded(
        &mut Cursor::new(&outer),
        outer.len() as u64,
        BarSelector::Position(0),
        MAX_NESTED_ARCHIVE_BYTES,
        &|| false,
    )
    .unwrap();
    for (selector, expected) in [
        (BarSelector::Position(0), b"old1".as_slice()),
        (BarSelector::Position(1), b"nested-new".as_slice()),
    ] {
        let bytes = read_entry_bounded(
            &mut Cursor::new(&nested),
            nested.len() as u64,
            selector,
            64,
            &|| false,
        )
        .unwrap();
        assert_eq!(bytes, expected);
    }
    drop(pkg);
    drop(prepared);

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh1_first.hed")).unwrap(),
        original.0
    );
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh1_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn missing_nested_motion_set_bar_is_created_installed_and_rolled_back() {
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("kh2_room0.ard", &bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![missing_nested_motion_set_operation(
            "kh2_room0.ard",
            b"new animation",
        )],
    )
    .unwrap();
    let prepared = fixture
        .adapter()
        .prepare(
            &plan,
            &Provider(b"new animation"),
            &fixture.stage,
            &mut |_| true,
        )
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    let hed = fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap();
    let mut pkg = File::open(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap();
    let index = Index::read(&mut Cursor::new(hed), pkg.metadata().unwrap().len()).unwrap();
    let bundle = Bundle::read(&mut pkg, &index.entries()[0]).unwrap();
    let mut outer = Vec::new();
    bundle
        .copy_plaintext_base(&mut pkg, &mut outer, &mut |_, _| true)
        .unwrap();
    let nested = read_entry_bounded(
        &mut Cursor::new(&outer),
        outer.len() as u64,
        BarSelector::Named {
            kind: 20,
            name: *b"MSET",
        },
        MAX_NESTED_ARCHIVE_BYTES,
        &|| false,
    )
    .unwrap();
    let directory = read_directory(&mut Cursor::new(&nested), nested.len() as u64).unwrap();
    assert_eq!(
        directory.motionset,
        moogle_formats_bar::MotionsetType::Player
    );
    assert_eq!(
        read_entry_bounded(
            &mut Cursor::new(&nested),
            nested.len() as u64,
            BarSelector::Named {
                kind: 9,
                name: *b"idle",
            },
            64,
            &|| false,
        )
        .unwrap(),
        b"new animation"
    );
    drop(pkg);
    drop(prepared);

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap(),
        original.0
    );
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn cancelling_missing_nested_bar_creation_does_not_modify_the_installation() {
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("kh2_room0.ard", &bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![missing_nested_motion_set_operation(
            "kh2_room0.ard",
            b"new animation",
        )],
    )
    .unwrap();
    let result = fixture.adapter().prepare(
        &plan,
        &Provider(b"new animation"),
        &fixture.stage,
        &mut |event| event.phase != "creating-nested-archive",
    );
    assert!(matches!(result, Err(Error::Archive(BarError::Cancelled))));
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap(),
        original.0
    );
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn cancelling_nested_archive_preparation_does_not_modify_the_installation() {
    let fixture = Fixture::new();
    let original = plaintext_pair_with_bar("room0.ard", &nested_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh1_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh1_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![nested_archive_operation("room0.ard", b"nested-new")],
    )
    .unwrap();
    let result = fixture.adapter().prepare(
        &plan,
        &Provider(b"nested-new"),
        &fixture.stage,
        &mut |event| event.phase != "reading-nested-archive",
    );
    assert!(matches!(result, Err(Error::Archive(_))));
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh1_first.hed")).unwrap(),
        original.0
    );
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh1_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn archive_recipe_depth_is_rejected_before_staging() {
    let fixture = Fixture::new();
    let bytes = b"replacement";
    let content = ContentRef {
        package: ModId::new("test.deep-archive").unwrap(),
        path: VirtualPath::new("content/replacement").unwrap(),
        size: bytes.len() as u64,
        digest: Digest::new(Sha256::digest(bytes).into()),
    };
    let mut recipe = ArchiveRecipe {
        format: ArchiveFormat::BarV1,
        entries: vec![ArchiveEntryRecipe {
            selector: ArchiveEntrySelector::Position(0),
            action: ArchiveEntryAction::Replace(content.clone()),
        }],
    };
    for _ in 0..MAX_ARCHIVE_RECIPE_DEPTH {
        recipe = ArchiveRecipe {
            format: ArchiveFormat::BarV1,
            entries: vec![ArchiveEntryRecipe {
                selector: ArchiveEntrySelector::Position(0),
                action: ArchiveEntryAction::Transform(Box::new(recipe)),
            }],
        };
    }
    let plan = PatchPlan::new(
        fixture.id,
        vec![PatchOperation {
            source_mod: content.package,
            target: AssetTarget::Path(VirtualPath::new("room0.ard").unwrap()),
            action: PatchAction::Transform(recipe),
        }],
    )
    .unwrap();
    assert!(matches!(
        fixture.adapter().validate_plan(&plan, &mut |_| true),
        Err(Error::Unsupported(_))
    ));
}

#[test]
fn encoded_remastered_archive_is_decoded_rebuilt_and_rolled_back() {
    let fixture = Fixture::new();
    let original = encoded_remastered_bar_pair("room0.ard");
    fs::write(fixture.game.join("Image/dt/kh1_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh1_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![archive_operation(
            "remastered/room0.ard/archive.bin",
            ArchiveEntrySelector::Position(1),
            b"new-two",
        )],
    )
    .unwrap();
    let prepared = fixture
        .adapter()
        .prepare(&plan, &Provider(b"new-two"), &fixture.stage, &mut |_| true)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh1_first.pkg")).unwrap(),
        original.1
    );
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    let hed = fs::read(fixture.game.join("Image/dt/kh1_first.hed")).unwrap();
    let mut pkg = File::open(fixture.game.join("Image/dt/kh1_first.pkg")).unwrap();
    let index = Index::read(&mut Cursor::new(hed), pkg.metadata().unwrap().len()).unwrap();
    let bundle = Bundle::read(&mut pkg, &index.entries()[0]).unwrap();
    assert_eq!(bundle.sections[0].storage_code, -2);
    let mut rebuilt = Vec::new();
    bundle
        .copy_decoded_section(&mut pkg, "archive.bin", &mut rebuilt, &mut |_, _| true)
        .unwrap();
    let directory = read_directory(&mut Cursor::new(&rebuilt), rebuilt.len() as u64).unwrap();
    for (selector, expected) in [
        (BarSelector::Position(0), b"old1".as_slice()),
        (BarSelector::Position(1), b"new-two".as_slice()),
    ] {
        let entry = &directory.entries[directory.select(selector).unwrap()];
        let start = entry.offset as usize;
        assert_eq!(&rebuilt[start..start + entry.size as usize], expected);
    }
    drop(pkg);
    drop(prepared);

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh1_first.hed")).unwrap(),
        original.0
    );
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh1_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn archive_recipes_for_distinct_entries_compose_in_plan_order() {
    let f = Fixture::new();
    let original = plaintext_bar_pair("room0.ard");
    fs::write(f.game.join("Image/dt/kh1_first.hed"), &original.0).unwrap();
    fs::write(f.game.join("Image/dt/kh1_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        f.id,
        vec![
            archive_operation("room0.ard", ArchiveEntrySelector::Position(0), b"shared"),
            archive_operation("room0.ard", ArchiveEntrySelector::Position(1), b"shared"),
        ],
    )
    .unwrap();
    let prepared = f
        .adapter()
        .prepare(&plan, &Provider(b"shared"), &f.stage, &mut |_| true)
        .unwrap();
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    let hed = fs::read(f.game.join("Image/dt/kh1_first.hed")).unwrap();
    let mut pkg = File::open(f.game.join("Image/dt/kh1_first.pkg")).unwrap();
    let index = Index::read(&mut Cursor::new(hed), pkg.metadata().unwrap().len()).unwrap();
    let bundle = Bundle::read(&mut pkg, &index.entries()[0]).unwrap();
    let mut rebuilt = Vec::new();
    bundle
        .copy_plaintext_base(&mut pkg, &mut rebuilt, &mut |_, _| true)
        .unwrap();
    let directory = read_directory(&mut Cursor::new(&rebuilt), rebuilt.len() as u64).unwrap();
    for position in 0..2 {
        let entry = &directory.entries[directory.select(BarSelector::Position(position)).unwrap()];
        let start = entry.offset as usize;
        assert_eq!(&rebuilt[start..start + entry.size as usize], b"shared");
    }
    drop(pkg);
    drop(prepared);
    FileInstaller::open_existing(&f.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(f.game.join("Image/dt/kh1_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn named_copy_leaf_appends_transactionally_and_restores_the_original_bar() {
    let fixture = Fixture::new();
    let original = plaintext_bar_pair("room0.ard");
    fs::write(fixture.game.join("Image/dt/kh1_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh1_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![archive_operation(
            "room0.ard",
            ArchiveEntrySelector::Named {
                kind: 22,
                name: *b"EVT0",
            },
            b"new-event",
        )],
    )
    .unwrap();
    let prepared = fixture
        .adapter()
        .prepare(&plan, &Provider(b"new-event"), &fixture.stage, &mut |_| {
            true
        })
        .unwrap();
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    let hed = fs::read(fixture.game.join("Image/dt/kh1_first.hed")).unwrap();
    let mut pkg = File::open(fixture.game.join("Image/dt/kh1_first.pkg")).unwrap();
    let index = Index::read(&mut Cursor::new(hed), pkg.metadata().unwrap().len()).unwrap();
    let bundle = Bundle::read(&mut pkg, &index.entries()[0]).unwrap();
    let mut rebuilt = Vec::new();
    bundle
        .copy_plaintext_base(&mut pkg, &mut rebuilt, &mut |_, _| true)
        .unwrap();
    let directory = read_directory(&mut Cursor::new(&rebuilt), rebuilt.len() as u64).unwrap();
    assert_eq!(directory.entries.len(), 3);
    let appended = &directory.entries[directory
        .select(BarSelector::Named {
            kind: 22,
            name: *b"EVT0",
        })
        .unwrap()];
    assert_eq!(
        &rebuilt[appended.offset as usize..(appended.offset + appended.size) as usize],
        b"new-event"
    );
    drop(pkg);
    drop(prepared);

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh1_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn archive_recipe_fails_closed_for_opaque_base_and_invalid_selector() {
    let f = Fixture::new();
    let plan = PatchPlan::new(
        f.id,
        vec![archive_operation(
            "room0.ard",
            ArchiveEntrySelector::Position(0),
            b"new",
        )],
    )
    .unwrap();
    assert!(
        f.adapter()
            .prepare(&plan, &Provider(b"new"), &f.stage, &mut |_| true)
            .is_err()
    );
    assert_eq!(fs::read_dir(&f.stage).unwrap().count(), 0);
    f.assert_original();

    let original = plaintext_bar_pair("room0.ard");
    fs::write(f.game.join("Image/dt/kh1_first.hed"), &original.0).unwrap();
    fs::write(f.game.join("Image/dt/kh1_first.pkg"), &original.1).unwrap();
    let invalid = PatchPlan::new(
        f.id,
        vec![archive_operation(
            "room0.ard",
            ArchiveEntrySelector::Position(99),
            b"new",
        )],
    )
    .unwrap();
    assert!(
        f.adapter()
            .prepare(&invalid, &Provider(b"new"), &f.stage, &mut |_| true)
            .is_err()
    );
    assert_eq!(fs::read_dir(&f.stage).unwrap().count(), 0);
    assert_eq!(
        fs::read(f.game.join("Image/dt/kh1_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn archive_recipe_cancellation_removes_every_partial_stage() {
    let f = Fixture::new();
    let original = plaintext_bar_pair("room0.ard");
    fs::write(f.game.join("Image/dt/kh1_first.hed"), &original.0).unwrap();
    fs::write(f.game.join("Image/dt/kh1_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        f.id,
        vec![archive_operation(
            "room0.ard",
            ArchiveEntrySelector::Position(1),
            b"new-two",
        )],
    )
    .unwrap();
    let mut total = 0;
    drop(
        f.adapter()
            .prepare(&plan, &Provider(b"new-two"), &f.stage, &mut |_| {
                total += 1;
                true
            })
            .unwrap(),
    );
    for stop in 0..total {
        let mut calls = 0;
        assert!(
            f.adapter()
                .prepare(&plan, &Provider(b"new-two"), &f.stage, &mut |_| {
                    let proceed = calls != stop;
                    calls += 1;
                    proceed
                })
                .is_err(),
            "cancel {stop}"
        );
        assert_eq!(fs::read_dir(&f.stage).unwrap().count(), 0);
        assert_eq!(
            fs::read(f.game.join("Image/dt/kh1_first.pkg")).unwrap(),
            original.1
        );
    }
}
