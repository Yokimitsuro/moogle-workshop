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

fn limit_table_fixture() -> Vec<u8> {
    let mut table = vec![0_u8; 136];
    put(&mut table, 0, 2);
    put(&mut table, 4, 2);
    for (offset, world, name, marker) in [
        (8, 0_u8, b"limit/SORA.lm".as_slice(), 0xaa),
        (72, 10_u8, b"limit/SORA_W10.lm".as_slice(), 0xbb),
    ] {
        table[offset] = 1;
        table[offset + 1] = 1;
        table[offset + 2] = 0;
        table[offset + 3] = 0;
        table[offset + 4..offset + 4 + name.len()].copy_from_slice(name);
        put(&mut table, offset + 36, 100);
        table[offset + 40..offset + 42].copy_from_slice(&200_u16.to_le_bytes());
        table[offset + 42..offset + 44].copy_from_slice(&300_u16.to_le_bytes());
        table[offset + 44] = world;
        table[offset + 45..offset + 64].fill(marker);
    }
    table
}

fn limit_bar_fixture() -> Vec<u8> {
    let table = limit_table_fixture();
    let mut bytes = vec![0; 128 + table.len()];
    bytes[..4].copy_from_slice(b"BAR\x01");
    put(&mut bytes, 4, 1);
    bytes[16..18].copy_from_slice(&2_u16.to_le_bytes());
    bytes[20..24].copy_from_slice(b"limt");
    put(&mut bytes, 24, 128);
    put(&mut bytes, 28, table.len() as u32);
    bytes[128..].copy_from_slice(&table);
    bytes
}

fn limit_patch_operation(path: &str, yaml: &[u8]) -> PatchOperation {
    limit_patch_operation_from(path, "test.limit-patch", "content/limt.yml", yaml)
}

fn limit_patch_operation_from(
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
                    name: *b"limt",
                },
                action: ArchiveEntryAction::ListPatch {
                    kind: ListPatchKind::Kh2Limit,
                    patches: vec![content],
                },
            }],
        }),
    }
}

#[test]
fn kh2_limit_patch_installs_and_rolls_back_exactly() {
    const YAML: &[u8] = b"- { Id: 1, Character: Sora, Summon: None, Group: 0, World: 10, Command: 999, Limit: 777 }";
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("00battle.bin", &limit_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![limit_patch_operation("00battle.bin", YAML)],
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
            name: *b"limt",
        },
        moogle_formats_kh2_list::MAX_TABLE_BYTES,
        &|| false,
    )
    .unwrap();
    assert_eq!(u16::from_le_bytes(table[112..114].try_into().unwrap()), 999);
    assert_eq!(u16::from_le_bytes(table[114..116].try_into().unwrap()), 777);
    assert_eq!(u16::from_le_bytes(table[48..50].try_into().unwrap()), 200);
    assert_eq!(&table[117..136], &[0xbb; 19]);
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
fn kh2_limit_patches_compose_low_to_high_precedence() {
    const LOWER: &[u8] = b"- { Id: 1, Character: Sora, Summon: None, Group: 0, World: 10, SpawnId: 101, Command: 202 }";
    const HIGHER: &[u8] =
        b"- { Id: 1, Character: Sora, Summon: None, Group: 0, World: 10, Command: 303 }";
    const CONTENT: &[(&str, &[u8])] = &[
        ("content/limt-lower.yml", LOWER),
        ("content/limt-higher.yml", HIGHER),
    ];
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("00battle.bin", &limit_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![
            limit_patch_operation_from(
                "00battle.bin",
                "test.limit-lower",
                "content/limt-lower.yml",
                LOWER,
            ),
            limit_patch_operation_from(
                "00battle.bin",
                "test.limit-higher",
                "content/limt-higher.yml",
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
            name: *b"limt",
        },
        moogle_formats_kh2_list::MAX_TABLE_BYTES,
        &|| false,
    )
    .unwrap();
    assert_eq!(u32::from_le_bytes(table[108..112].try_into().unwrap()), 101);
    assert_eq!(u16::from_le_bytes(table[112..114].try_into().unwrap()), 303);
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
fn limit_patch_rejects_wrong_routes_before_staging() {
    const YAML: &[u8] =
        b"- { Id: 1, Character: Sora, Summon: None, Group: 0, World: 0, Command: 20 }";
    let fixture = Kh2Fixture::new();
    for mut operation in [
        limit_patch_operation("03system.bin", YAML),
        limit_patch_operation("00battle.bin", YAML),
    ] {
        if operation.target == AssetTarget::Path(VirtualPath::new("00battle.bin").unwrap()) {
            let PatchAction::Transform(recipe) = &mut operation.action else {
                unreachable!();
            };
            recipe.entries[0].selector = ArchiveEntrySelector::Named {
                kind: 2,
                name: *b"magc",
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
