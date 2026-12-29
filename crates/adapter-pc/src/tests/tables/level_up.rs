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

fn level_up_table_fixture() -> Vec<u8> {
    const POINTER_COUNT: usize = 14;
    const LEVEL_COUNT: usize = 99;
    const ENTRY_BYTES: usize = 16;
    const POINTER_TABLE_BYTES: usize = 8 + POINTER_COUNT * 4;
    const BLOCK_BYTES: usize = 4 + LEVEL_COUNT * ENTRY_BYTES;
    let mut table = vec![0_u8; POINTER_TABLE_BYTES + 13 * BLOCK_BYTES];
    table[..4].copy_from_slice(&2_u32.to_le_bytes());
    table[4..8].copy_from_slice(&(POINTER_COUNT as u32).to_le_bytes());
    for pointer_index in 1..POINTER_COUNT {
        let block = POINTER_TABLE_BYTES + (pointer_index - 1) * BLOCK_BYTES;
        table[8 + pointer_index * 4..12 + pointer_index * 4]
            .copy_from_slice(&((block / 4) as u32).to_le_bytes());
        table[block..block + 4].copy_from_slice(&(LEVEL_COUNT as u32).to_le_bytes());
        for record in 0..LEVEL_COUNT {
            let offset = block + 4 + record * ENTRY_BYTES;
            table[offset..offset + 4]
                .copy_from_slice(&((pointer_index * 1000 + record) as i32).to_le_bytes());
            table[offset + 4] = pointer_index as u8;
            table[offset + 5] = record as u8;
            table[offset + 14..offset + 16].copy_from_slice(&0xabcd_u16.to_le_bytes());
        }
    }
    table
}

fn level_up_bar_fixture() -> Vec<u8> {
    let table = level_up_table_fixture();
    let mut bytes = vec![0; 128 + table.len()];
    bytes[..4].copy_from_slice(b"BAR\x01");
    put(&mut bytes, 4, 1);
    bytes[16..18].copy_from_slice(&2_u16.to_le_bytes());
    bytes[20..24].copy_from_slice(b"lvup");
    put(&mut bytes, 24, 128);
    put(&mut bytes, 28, table.len() as u32);
    bytes[128..].copy_from_slice(&table);
    bytes
}

fn level_up_patch_operation(path: &str, yaml: &[u8]) -> PatchOperation {
    level_up_patch_operation_from(path, "test.level-up-patch", "content/lvup.yml", yaml)
}

fn level_up_patch_operation_from(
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
                    name: *b"lvup",
                },
                action: ArchiveEntryAction::ListPatch {
                    kind: ListPatchKind::Kh2LevelUp,
                    patches: vec![content],
                },
            }],
        }),
    }
}

#[test]
fn kh2_level_up_patch_installs_and_rolls_back_exactly() {
    const YAML: &[u8] = b"Sora:\n  2:\n    Character: Sora\n    Level: 2\n    Exp: 100\n    Strength: 7\n    SwordAbility: 577\n";
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("00battle.bin", &level_up_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![level_up_patch_operation("00battle.bin", YAML)],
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
            name: *b"lvup",
        },
        moogle_formats_kh2_list::MAX_TABLE_BYTES,
        &|| false,
    )
    .unwrap();
    const SORA_LEVEL_TWO: usize = 64 + 4 + 16;
    assert_eq!(
        i32::from_le_bytes(
            table[SORA_LEVEL_TWO..SORA_LEVEL_TWO + 4]
                .try_into()
                .unwrap()
        ),
        100
    );
    assert_eq!(table[SORA_LEVEL_TWO + 4], 7);
    assert_eq!(
        u16::from_le_bytes(
            table[SORA_LEVEL_TWO + 8..SORA_LEVEL_TWO + 10]
                .try_into()
                .unwrap()
        ),
        577
    );
    assert_eq!(
        &table[SORA_LEVEL_TWO + 5..SORA_LEVEL_TWO + 8],
        &level_up_table_fixture()[SORA_LEVEL_TWO + 5..SORA_LEVEL_TWO + 8]
    );
    assert_eq!(
        &table[SORA_LEVEL_TWO + 10..SORA_LEVEL_TWO + 16],
        &level_up_table_fixture()[SORA_LEVEL_TWO + 10..SORA_LEVEL_TWO + 16]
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
fn kh2_level_up_patches_compose_low_to_high_precedence() {
    const LOWER: &[u8] = b"Sora: { 2: { Exp: 100, Strength: 7 } }";
    const HIGHER: &[u8] = b"Sora: { 2: { Exp: 200 } }";
    const CONTENT: &[(&str, &[u8])] = &[
        ("content/lvup-lower.yml", LOWER),
        ("content/lvup-higher.yml", HIGHER),
    ];
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("00battle.bin", &level_up_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![
            level_up_patch_operation_from(
                "00battle.bin",
                "test.level-up-lower",
                "content/lvup-lower.yml",
                LOWER,
            ),
            level_up_patch_operation_from(
                "00battle.bin",
                "test.level-up-higher",
                "content/lvup-higher.yml",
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
            name: *b"lvup",
        },
        moogle_formats_kh2_list::MAX_TABLE_BYTES,
        &|| false,
    )
    .unwrap();
    const SORA_LEVEL_TWO: usize = 64 + 4 + 16;
    assert_eq!(
        i32::from_le_bytes(
            table[SORA_LEVEL_TWO..SORA_LEVEL_TWO + 4]
                .try_into()
                .unwrap()
        ),
        200
    );
    assert_eq!(table[SORA_LEVEL_TWO + 4], 7);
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
fn level_up_patch_rejects_wrong_routes_before_staging() {
    const YAML: &[u8] = b"Sora: { 2: { Exp: 100 } }";
    let fixture = Kh2Fixture::new();
    for mut operation in [
        level_up_patch_operation("03system.bin", YAML),
        level_up_patch_operation("00battle.bin", YAML),
    ] {
        if operation.target == AssetTarget::Path(VirtualPath::new("00battle.bin").unwrap()) {
            let PatchAction::Transform(recipe) = &mut operation.action else {
                unreachable!();
            };
            recipe.entries[0].selector = ArchiveEntrySelector::Named {
                kind: 2,
                name: *b"lvpm",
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
