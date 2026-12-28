use moogle_domain::{
    ArchiveEntryAction, ArchiveEntryRecipe, ArchiveEntrySelector, ArchiveFormat, ArchiveRecipe,
    AssetTarget, ContentRef, Digest, ListPatchKind, ModId, PatchAction, PatchOperation, PatchPlan,
    VirtualPath,
};
use moogle_formats_bar::{Selector as BarSelector, read_entry_bounded};
use moogle_formats_pc_package::{Bundle, Index};
use moogle_transaction::{FileInstaller, InstallControl};
use sha2::{Digest as _, Sha256};
use std::fs;
use std::fs::File;
use std::io::Cursor;

use crate::error::Error;
use crate::tests::content::{PathProvider, Provider};
use crate::tests::fixture::{Fixture, Kh2Fixture, plaintext_pair_with_bar, put};

fn treasure_table_fixture() -> Vec<u8> {
    vec![
        3, 0, 2, 0, 2, 0, 91, 1, 0, 4, 9, 3, 52, 18, 7, 0, 7, 0, 8, 0, 1, 8, 2, 1, 33, 0, 9, 0,
    ]
}

fn treasure_bar_fixture() -> Vec<u8> {
    let table = treasure_table_fixture();
    let mut bytes = vec![0; 128 + table.len()];
    bytes[..4].copy_from_slice(b"BAR\x01");
    put(&mut bytes, 4, 1);
    bytes[16..18].copy_from_slice(&2_u16.to_le_bytes());
    bytes[20..24].copy_from_slice(b"trsr");
    put(&mut bytes, 24, 128);
    put(&mut bytes, 28, table.len() as u32);
    bytes[128..].copy_from_slice(&table);
    bytes
}

fn treasure_patch_operation(path: &str, yaml: &[u8]) -> PatchOperation {
    treasure_patch_operation_from(path, "test.treasure-patch", "content/treasures.yml", yaml)
}

fn treasure_patch_operation_from(
    path: &str,
    package: &str,
    source: &str,
    yaml: &[u8],
) -> PatchOperation {
    let content = ContentRef {
        package: ModId::new(package).unwrap(),
        path: VirtualPath::new(source).unwrap(),
        size: yaml.len() as u64,
        digest: Digest::new(Sha256::digest(yaml).into()),
    };
    PatchOperation {
        source_mod: content.package.clone(),
        target: AssetTarget::Path(VirtualPath::new(path).unwrap()),
        action: PatchAction::Transform(ArchiveRecipe {
            format: ArchiveFormat::BarV1,
            entries: vec![ArchiveEntryRecipe {
                selector: ArchiveEntrySelector::Named {
                    kind: 2,
                    name: *b"trsr",
                },
                action: ArchiveEntryAction::ListPatch {
                    kind: ListPatchKind::Kh2Treasure,
                    patches: vec![content],
                },
            }],
        }),
    }
}

#[test]
fn kh2_treasure_list_patch_is_installed_and_rolled_back_exactly() {
    const YAML: &[u8] = b"2:\n  ItemId: 347\n  EventId: 4660\n";
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("kh2_room0.ard", &treasure_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![treasure_patch_operation("kh2_room0.ard", YAML)],
    )
    .unwrap();
    let prepared = fixture
        .adapter()
        .prepare(&plan, &Provider(YAML), &fixture.stage, &mut |_| true)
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
    let rebuilt_len = rebuilt.len() as u64;
    let table = read_entry_bounded(
        &mut Cursor::new(rebuilt),
        rebuilt_len,
        BarSelector::Named {
            kind: 2,
            name: *b"trsr",
        },
        moogle_formats_kh2_list::MAX_TABLE_BYTES,
        &|| false,
    )
    .unwrap();
    assert_eq!(&table[6..8], &347_u16.to_le_bytes());
    assert_eq!(&table[12..14], &4660_u16.to_le_bytes());
    drop(pkg);
    drop(prepared);

    let mut installer = FileInstaller::open(&fixture.game, fixture.id).unwrap();
    installer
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
fn treasure_list_patches_compose_low_to_high_precedence() {
    const LOWER: &[u8] = b"2:\n  ItemId: 100\n  EventId: 4660\n";
    const HIGHER: &[u8] = b"2:\n  ItemId: 200\n";
    const CONTENT: &[(&str, &[u8])] =
        &[("content/lower.yml", LOWER), ("content/higher.yml", HIGHER)];
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("kh2_room0.ard", &treasure_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![
            treasure_patch_operation_from(
                "kh2_room0.ard",
                "test.treasure-lower",
                "content/lower.yml",
                LOWER,
            ),
            treasure_patch_operation_from(
                "kh2_room0.ard",
                "test.treasure-higher",
                "content/higher.yml",
                HIGHER,
            ),
        ],
    )
    .unwrap();
    let prepared = fixture
        .adapter()
        .prepare(&plan, &PathProvider(CONTENT), &fixture.stage, &mut |_| true)
        .unwrap();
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
    let rebuilt_len = rebuilt.len() as u64;
    let table = read_entry_bounded(
        &mut Cursor::new(rebuilt),
        rebuilt_len,
        BarSelector::Named {
            kind: 2,
            name: *b"trsr",
        },
        moogle_formats_kh2_list::MAX_TABLE_BYTES,
        &|| false,
    )
    .unwrap();
    assert_eq!(&table[6..8], &200_u16.to_le_bytes());
    assert_eq!(&table[12..14], &4660_u16.to_le_bytes());
    drop(pkg);
    drop(prepared);

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn treasure_list_patch_is_game_gated_and_cancellable_without_partial_stage() {
    const YAML: &[u8] = b"2: { ItemId: 347 }";
    let kh1 = Fixture::new();
    let kh1_plan =
        PatchPlan::new(kh1.id, vec![treasure_patch_operation("room0.ard", YAML)]).unwrap();
    assert!(matches!(
        kh1.adapter().validate_plan(&kh1_plan, &mut |_| true),
        Err(Error::Unsupported(_))
    ));
    kh1.assert_original();

    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("kh2_room0.ard", &treasure_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![treasure_patch_operation("kh2_room0.ard", YAML)],
    )
    .unwrap();
    let calls = std::cell::Cell::new(0);
    fixture
        .adapter()
        .prepare(&plan, &Provider(YAML), &fixture.stage, &mut |_| {
            calls.set(calls.get() + 1);
            true
        })
        .unwrap();
    for stop in 1..=calls.get() {
        let current = std::cell::Cell::new(0);
        let result = fixture
            .adapter()
            .prepare(&plan, &Provider(YAML), &fixture.stage, &mut |_| {
                current.set(current.get() + 1);
                current.get() != stop
            });
        assert!(result.is_err(), "cancel boundary {stop}");
        assert_eq!(fs::read_dir(&fixture.stage).unwrap().count(), 0);
        assert_eq!(
            fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
            original.1
        );
    }
}
