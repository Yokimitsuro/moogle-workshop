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

fn enemy_params_table_fixture() -> Vec<u8> {
    const ENTRY_BYTES: usize = 92;
    let mut table = vec![0_u8; 8 + ENTRY_BYTES * 2];
    put(&mut table, 0, 2);
    put(&mut table, 4, 2);
    for (record_index, id, level, seed) in [(0_usize, 1_u16, 10_u16, 100_u16), (1, 2, 20, 200)] {
        let offset = 8 + record_index * ENTRY_BYTES;
        table[offset..offset + 2].copy_from_slice(&id.to_le_bytes());
        table[offset + 2..offset + 4].copy_from_slice(&level.to_le_bytes());
        for index in 0..32 {
            table[offset + 4 + index * 2..offset + 6 + index * 2]
                .copy_from_slice(&(seed + index as u16).to_le_bytes());
        }
        for (index, field_offset) in (68..ENTRY_BYTES).step_by(2).enumerate() {
            table[offset + field_offset..offset + field_offset + 2]
                .copy_from_slice(&(seed + 100 + index as u16).to_le_bytes());
        }
    }
    table
}

fn enemy_params_bar_fixture() -> Vec<u8> {
    let table = enemy_params_table_fixture();
    let mut bytes = vec![0; 128 + table.len()];
    bytes[..4].copy_from_slice(b"BAR\x01");
    put(&mut bytes, 4, 1);
    bytes[16..18].copy_from_slice(&2_u16.to_le_bytes());
    bytes[20..24].copy_from_slice(b"enmp");
    put(&mut bytes, 24, 128);
    put(&mut bytes, 28, table.len() as u32);
    bytes[128..].copy_from_slice(&table);
    bytes
}

fn enemy_params_patch_operation(path: &str, yaml: &[u8]) -> PatchOperation {
    enemy_params_patch_operation_from(path, "test.enemy-params", "content/enmp.yml", yaml)
}

fn enemy_params_patch_operation_from(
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
                    name: *b"enmp",
                },
                action: ArchiveEntryAction::ListPatch {
                    kind: ListPatchKind::Kh2EnemyParams,
                    patches: vec![content],
                },
            }],
        }),
    }
}

#[test]
fn kh2_enemy_params_patch_installs_and_rolls_back_exactly() {
    const YAML: &[u8] = b"- { Id: 2, Level: 0, Health: [900, 901], FireWeakness: 250 }";
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("00battle.bin", &enemy_params_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![enemy_params_patch_operation("00battle.bin", YAML)],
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
            name: *b"enmp",
        },
        moogle_formats_kh2_list::MAX_TABLE_BYTES,
        &|| false,
    )
    .unwrap();
    let offset = 8 + 92;
    assert_eq!(
        u16::from_le_bytes(table[offset + 2..offset + 4].try_into().unwrap()),
        0
    );
    assert_eq!(
        u16::from_le_bytes(table[offset + 4..offset + 6].try_into().unwrap()),
        900
    );
    assert_eq!(
        u16::from_le_bytes(table[offset + 6..offset + 8].try_into().unwrap()),
        901
    );
    assert_eq!(
        &table[offset + 8..offset + 68],
        &enemy_params_table_fixture()[offset + 8..offset + 68]
    );
    assert_eq!(
        u16::from_le_bytes(table[offset + 74..offset + 76].try_into().unwrap()),
        250
    );
    assert_eq!(&table[8..100], &enemy_params_table_fixture()[8..100]);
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
fn kh2_enemy_params_patches_compose_low_to_high_precedence() {
    const LOWER: &[u8] = b"- { Id: 2, Level: 40, Prize: 41 }";
    const HIGHER: &[u8] = b"- { Id: 2, Level: 50 }";
    const CONTENT: &[(&str, &[u8])] = &[
        ("content/enmp-lower.yml", LOWER),
        ("content/enmp-higher.yml", HIGHER),
    ];
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("00battle.bin", &enemy_params_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![
            enemy_params_patch_operation_from(
                "00battle.bin",
                "test.enemy-lower",
                "content/enmp-lower.yml",
                LOWER,
            ),
            enemy_params_patch_operation_from(
                "00battle.bin",
                "test.enemy-higher",
                "content/enmp-higher.yml",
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
            name: *b"enmp",
        },
        moogle_formats_kh2_list::MAX_TABLE_BYTES,
        &|| false,
    )
    .unwrap();
    let offset = 8 + 92;
    assert_eq!(
        u16::from_le_bytes(table[offset + 2..offset + 4].try_into().unwrap()),
        50
    );
    assert_eq!(
        u16::from_le_bytes(table[offset + 88..offset + 90].try_into().unwrap()),
        41
    );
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
fn enemy_params_patch_rejects_wrong_routes_and_cancellation_before_staging() {
    const YAML: &[u8] = b"- { Id: 1, Level: 2 }";
    let fixture = Kh2Fixture::new();
    for mut operation in [
        enemy_params_patch_operation("03system.bin", YAML),
        enemy_params_patch_operation("00battle.bin", YAML),
    ] {
        if operation.target == AssetTarget::Path(VirtualPath::new("00battle.bin").unwrap()) {
            let PatchAction::Transform(recipe) = &mut operation.action else {
                unreachable!();
            };
            recipe.entries[0].selector = ArchiveEntrySelector::Named {
                kind: 2,
                name: *b"vtbl",
            };
        }
        let plan = PatchPlan::new(fixture.id, vec![operation]).unwrap();
        assert!(matches!(
            fixture.adapter().validate_plan(&plan, &mut |_| true),
            Err(Error::Unsupported(_))
        ));
        assert_eq!(fs::read_dir(&fixture.stage).unwrap().count(), 0);
    }

    let original = plaintext_pair_with_bar("00battle.bin", &enemy_params_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![enemy_params_patch_operation("00battle.bin", YAML)],
    )
    .unwrap();
    assert!(matches!(
        fixture
            .adapter()
            .prepare(&plan, &Provider(YAML), &fixture.stage, &mut |_| false),
        Err(Error::Cancelled)
    ));
    assert_eq!(fs::read_dir(&fixture.stage).unwrap().count(), 0);
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}
