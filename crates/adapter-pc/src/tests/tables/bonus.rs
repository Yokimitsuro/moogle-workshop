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
use crate::tests::fixture::{Kh2Fixture, plaintext_pair_with_bar, put};

fn bonus_table_fixture() -> Vec<u8> {
    let mut table = vec![0_u8; 40];
    put(&mut table, 0, 2);
    put(&mut table, 4, 2);
    table[8..24].copy_from_slice(&[
        2, 1, 10, 11, 12, 13, 14, 15, 0x34, 0x12, 0x78, 0x56, 1, 2, 3, 4,
    ]);
    table[24..40].copy_from_slice(&[
        2, 2, 20, 21, 22, 23, 24, 25, 0x11, 0x11, 0x22, 0x22, 5, 6, 7, 8,
    ]);
    table
}

fn bonus_bar_fixture() -> Vec<u8> {
    let table = bonus_table_fixture();
    let mut bytes = vec![0; 128 + table.len()];
    bytes[..4].copy_from_slice(b"BAR\x01");
    put(&mut bytes, 4, 1);
    bytes[16..18].copy_from_slice(&2_u16.to_le_bytes());
    bytes[20..24].copy_from_slice(b"bons");
    put(&mut bytes, 24, 128);
    put(&mut bytes, 28, table.len() as u32);
    bytes[128..].copy_from_slice(&table);
    bytes
}

fn bonus_patch_operation(path: &str, yaml: &[u8]) -> PatchOperation {
    bonus_patch_operation_from(path, "test.bonus-patch", "content/bons.yml", yaml)
}

fn bonus_patch_operation_from(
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
                    name: *b"bons",
                },
                action: ArchiveEntryAction::ListPatch {
                    kind: ListPatchKind::Kh2Bonus,
                    patches: vec![content],
                },
            }],
        }),
    }
}

#[test]
fn kh2_bonus_patch_installs_and_rolls_back_exactly() {
    const YAML: &[u8] = b"2: { Sora: { HpIncrease: 30, BonusItem1: 99 } }";
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("00battle.bin", &bonus_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![bonus_patch_operation("00battle.bin", YAML)],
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
            name: *b"bons",
        },
        moogle_formats_kh2_list::MAX_TABLE_BYTES,
        &|| false,
    )
    .unwrap();
    assert_eq!(table[10], 30);
    assert_eq!(u16::from_le_bytes(table[16..18].try_into().unwrap()), 99);
    assert_eq!(&table[11..16], &bonus_table_fixture()[11..16]);
    assert_eq!(&table[18..], &bonus_table_fixture()[18..]);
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
fn kh2_bonus_patches_compose_low_to_high_precedence() {
    const LOWER: &[u8] = b"2: { Sora: { HpIncrease: 30, MpIncrease: 31 } }";
    const HIGHER: &[u8] = b"2: { Sora: { HpIncrease: 40 } }";
    const CONTENT: &[(&str, &[u8])] = &[
        ("content/bons-lower.yml", LOWER),
        ("content/bons-higher.yml", HIGHER),
    ];
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("00battle.bin", &bonus_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![
            bonus_patch_operation_from(
                "00battle.bin",
                "test.bonus-lower",
                "content/bons-lower.yml",
                LOWER,
            ),
            bonus_patch_operation_from(
                "00battle.bin",
                "test.bonus-higher",
                "content/bons-higher.yml",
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
            name: *b"bons",
        },
        moogle_formats_kh2_list::MAX_TABLE_BYTES,
        &|| false,
    )
    .unwrap();
    assert_eq!(table[10], 40);
    assert_eq!(table[11], 31);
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
fn bonus_patch_rejects_wrong_routes_before_staging() {
    const YAML: &[u8] = b"2: { Sora: { HpIncrease: 30 } }";
    let fixture = Kh2Fixture::new();
    for mut operation in [
        bonus_patch_operation("03system.bin", YAML),
        bonus_patch_operation("00battle.bin", YAML),
    ] {
        if operation.target == AssetTarget::Path(VirtualPath::new("00battle.bin").unwrap()) {
            let PatchAction::Transform(recipe) = &mut operation.action else {
                unreachable!();
            };
            recipe.entries[0].selector = ArchiveEntrySelector::Named {
                kind: 2,
                name: *b"lvup",
            };
        }
        let plan = PatchPlan::new(fixture.id, vec![operation]).unwrap();
        assert!(matches!(
            fixture.adapter().validate_plan(&plan, &mut |_| true),
            Err(Error::Unsupported(_))
        ));
        assert_eq!(fs::read_dir(&fixture.stage).unwrap().count(), 0);
    }
}
