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

fn magic_table_fixture() -> Vec<u8> {
    let mut table = vec![0_u8; 120];
    put(&mut table, 0, 1);
    put(&mut table, 4, 2);
    for (offset, world, name, marker) in [
        (8, 0_u8, b"magic/FIRE_1.mag".as_slice(), 0xaa),
        (64, 10_u8, b"magic/FIRE_1x.mag".as_slice(), 0xbb),
    ] {
        table[offset] = 0;
        table[offset + 1] = 1;
        table[offset + 2] = world;
        table[offset + 3] = marker;
        table[offset + 4..offset + 4 + name.len()].copy_from_slice(name);
        table[offset + 36..offset + 38].copy_from_slice(&10_u16.to_le_bytes());
        table[offset + 38..offset + 40].copy_from_slice(&20_u16.to_le_bytes());
        table[offset + 40..offset + 42].copy_from_slice(&(-2_i16).to_le_bytes());
        table[offset + 42..offset + 44].copy_from_slice(&3_i16.to_le_bytes());
        table[offset + 44..offset + 46].copy_from_slice(&4_i16.to_le_bytes());
        table[offset + 46..offset + 48].copy_from_slice(&5_i16.to_le_bytes());
        table[offset + 48..offset + 50].copy_from_slice(&6_i16.to_le_bytes());
        table[offset + 50..offset + 52].copy_from_slice(&7_i16.to_le_bytes());
        table[offset + 52..offset + 55].copy_from_slice(&[8, 9, 10]);
        table[offset + 55] = marker;
    }
    table
}

fn magic_bar_fixture() -> Vec<u8> {
    let table = magic_table_fixture();
    let mut bytes = vec![0; 128 + table.len()];
    bytes[..4].copy_from_slice(b"BAR\x01");
    put(&mut bytes, 4, 1);
    bytes[16..18].copy_from_slice(&2_u16.to_le_bytes());
    bytes[20..24].copy_from_slice(b"magc");
    put(&mut bytes, 24, 128);
    put(&mut bytes, 28, table.len() as u32);
    bytes[128..].copy_from_slice(&table);
    bytes
}

fn magic_patch_operation(path: &str, yaml: &[u8]) -> PatchOperation {
    magic_patch_operation_from(path, "test.magic-patch", "content/magc.yml", yaml)
}

fn magic_patch_operation_from(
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
                    name: *b"magc",
                },
                action: ArchiveEntryAction::ListPatch {
                    kind: ListPatchKind::Kh2Magic,
                    patches: vec![content],
                },
            }],
        }),
    }
}

#[test]
fn kh2_magic_patch_installs_and_rolls_back_exactly() {
    const YAML: &[u8] = b"- { Id: 0, Level: 1, World: 10, Command: 99, VoiceSelf: -1 }";
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("00battle.bin", &magic_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![magic_patch_operation("00battle.bin", YAML)],
    )
    .unwrap();
    let prepared = fixture
        .adapter()
        .prepare(&plan, &Provider(YAML), &fixture.stage, &mut |_| true)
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
            name: *b"magc",
        },
        moogle_formats_kh2_list::MAX_TABLE_BYTES,
        &|| false,
    )
    .unwrap();
    assert_eq!(u16::from_le_bytes(table[102..104].try_into().unwrap()), 99);
    assert_eq!(table[118], 255);
    assert_eq!(u16::from_le_bytes(table[46..48].try_into().unwrap()), 20);
    assert_eq!(table[67], 0xbb);
    assert_eq!(table[119], 0xbb);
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
fn kh2_magic_patches_compose_low_to_high_precedence() {
    const LOWER: &[u8] = b"- { Id: 0, Level: 1, World: 10, Item: 21, Command: 22 }";
    const HIGHER: &[u8] = b"- { Id: 0, Level: 1, World: 10, Command: 30 }";
    const CONTENT: &[(&str, &[u8])] = &[
        ("content/magc-lower.yml", LOWER),
        ("content/magc-higher.yml", HIGHER),
    ];
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("00battle.bin", &magic_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![
            magic_patch_operation_from(
                "00battle.bin",
                "test.magic-lower",
                "content/magc-lower.yml",
                LOWER,
            ),
            magic_patch_operation_from(
                "00battle.bin",
                "test.magic-higher",
                "content/magc-higher.yml",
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
            name: *b"magc",
        },
        moogle_formats_kh2_list::MAX_TABLE_BYTES,
        &|| false,
    )
    .unwrap();
    assert_eq!(u16::from_le_bytes(table[100..102].try_into().unwrap()), 21);
    assert_eq!(u16::from_le_bytes(table[102..104].try_into().unwrap()), 30);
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
fn magic_patch_rejects_wrong_routes_before_staging() {
    const YAML: &[u8] = b"- { Id: 0, Level: 1, World: 0, Command: 20 }";
    let fixture = Kh2Fixture::new();
    for mut operation in [
        magic_patch_operation("03system.bin", YAML),
        magic_patch_operation("00battle.bin", YAML),
    ] {
        if operation.target == AssetTarget::Path(VirtualPath::new("00battle.bin").unwrap()) {
            let PatchAction::Transform(recipe) = &mut operation.action else {
                unreachable!();
            };
            recipe.entries[0].selector = ArchiveEntrySelector::Named {
                kind: 2,
                name: *b"btlv",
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
