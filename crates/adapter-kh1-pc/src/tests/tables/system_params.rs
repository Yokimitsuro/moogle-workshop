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

fn system_params_table_fixture() -> Vec<u8> {
    let mut table = vec![0_u8; 388];
    put(&mut table, 0, 1);
    put(&mut table, 4, 8);
    for index in 0..95 {
        let offset = 8 + index * 4;
        table[offset..offset + 4].copy_from_slice(&(index as f32 + 0.5).to_le_bytes());
    }
    table
}

fn system_params_bar_fixture() -> Vec<u8> {
    let table = system_params_table_fixture();
    let mut preferences = vec![0_u8; 128 + table.len()];
    preferences[..4].copy_from_slice(b"BAR\x01");
    put(&mut preferences, 4, 1);
    preferences[16..18].copy_from_slice(&2_u16.to_le_bytes());
    preferences[20..24].copy_from_slice(b"sstm");
    put(&mut preferences, 24, 128);
    put(&mut preferences, 28, table.len() as u32);
    preferences[128..].copy_from_slice(&table);

    let mut system = vec![0_u8; 128 + preferences.len()];
    system[..4].copy_from_slice(b"BAR\x01");
    put(&mut system, 4, 1);
    system[16..18].copy_from_slice(&1_u16.to_le_bytes());
    system[20..24].copy_from_slice(b"pref");
    put(&mut system, 24, 128);
    put(&mut system, 28, preferences.len() as u32);
    system[128..].copy_from_slice(&preferences);
    system
}

fn system_params_patch_operation(path: &str, yaml: &[u8]) -> PatchOperation {
    system_params_patch_operation_from(path, "test.system-params", "content/sstm.yml", yaml)
}

fn system_params_patch_operation_from(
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
                    kind: 1,
                    name: *b"pref",
                },
                action: ArchiveEntryAction::Transform(Box::new(ArchiveRecipe {
                    format: ArchiveFormat::BarV1,
                    entries: vec![ArchiveEntryRecipe {
                        selector: ArchiveEntrySelector::Named {
                            kind: 2,
                            name: *b"sstm",
                        },
                        action: ArchiveEntryAction::ListPatch {
                            kind: ListPatchKind::Kh2SystemParams,
                            patches: vec![content],
                        },
                    }],
                })),
            }],
        }),
    }
}

#[test]
fn kh2_system_params_patch_installs_and_rolls_back_exactly() {
    const YAML: &[u8] = b"CeilingStop: 9.5\nAntiFormDriveCount: -4\nDefenseMasterRatio: 17\n";
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("03system.bin", &system_params_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![system_params_patch_operation("03system.bin", YAML)],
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
    let preferences = read_entry_bounded(
        &mut Cursor::new(rebuilt),
        rebuilt_len,
        BarSelector::Named {
            kind: 1,
            name: *b"pref",
        },
        moogle_formats_kh2_list::MAX_TABLE_BYTES,
        &|| false,
    )
    .unwrap();
    let preferences_len = preferences.len() as u64;
    let table = read_entry_bounded(
        &mut Cursor::new(preferences),
        preferences_len,
        BarSelector::Named {
            kind: 2,
            name: *b"sstm",
        },
        moogle_formats_kh2_list::MAX_TABLE_BYTES,
        &|| false,
    )
    .unwrap();
    assert_eq!(f32::from_le_bytes(table[8..12].try_into().unwrap()), 9.5);
    assert_eq!(i32::from_le_bytes(table[148..152].try_into().unwrap()), -4);
    assert_eq!(i32::from_le_bytes(table[384..388].try_into().unwrap()), 17);
    assert_eq!(&table[12..148], &system_params_table_fixture()[12..148]);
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
fn kh2_system_params_patches_compose_low_to_high_precedence() {
    const LOWER: &[u8] = b"CeilingStop: 40\nDefenseMasterRatio: 41\n";
    const HIGHER: &[u8] = b"CeilingStop: 50\n";
    const CONTENT: &[(&str, &[u8])] = &[
        ("content/sstm-lower.yml", LOWER),
        ("content/sstm-higher.yml", HIGHER),
    ];
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("03system.bin", &system_params_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![
            system_params_patch_operation_from(
                "03system.bin",
                "test.system-lower",
                "content/sstm-lower.yml",
                LOWER,
            ),
            system_params_patch_operation_from(
                "03system.bin",
                "test.system-higher",
                "content/sstm-higher.yml",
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
    let preferences = read_entry_bounded(
        &mut Cursor::new(rebuilt),
        rebuilt_len,
        BarSelector::Named {
            kind: 1,
            name: *b"pref",
        },
        moogle_formats_kh2_list::MAX_TABLE_BYTES,
        &|| false,
    )
    .unwrap();
    let preferences_len = preferences.len() as u64;
    let table = read_entry_bounded(
        &mut Cursor::new(preferences),
        preferences_len,
        BarSelector::Named {
            kind: 2,
            name: *b"sstm",
        },
        moogle_formats_kh2_list::MAX_TABLE_BYTES,
        &|| false,
    )
    .unwrap();
    assert_eq!(f32::from_le_bytes(table[8..12].try_into().unwrap()), 50.0);
    assert_eq!(i32::from_le_bytes(table[384..388].try_into().unwrap()), 41);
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
fn system_params_patch_rejects_wrong_routes_and_cancellation_before_staging() {
    const YAML: &[u8] = b"CeilingStop: 2";
    let fixture = Kh2Fixture::new();
    let mut wrong_outer_kind = system_params_patch_operation("03system.bin", YAML);
    let PatchAction::Transform(recipe) = &mut wrong_outer_kind.action else {
        unreachable!();
    };
    recipe.entries[0].selector = ArchiveEntrySelector::Named {
        kind: 2,
        name: *b"pref",
    };
    let mut wrong_inner_name = system_params_patch_operation("03system.bin", YAML);
    let PatchAction::Transform(recipe) = &mut wrong_inner_name.action else {
        unreachable!();
    };
    let ArchiveEntryAction::Transform(nested) = &mut recipe.entries[0].action else {
        unreachable!();
    };
    nested.entries[0].selector = ArchiveEntrySelector::Named {
        kind: 2,
        name: *b"sklt",
    };
    for operation in [
        system_params_patch_operation("00battle.bin", YAML),
        wrong_outer_kind,
        wrong_inner_name,
    ] {
        let plan = PatchPlan::new(fixture.id, vec![operation]).unwrap();
        assert!(matches!(
            fixture.adapter().validate_plan(&plan, &mut |_| true),
            Err(Error::Unsupported(_))
        ));
        assert_eq!(fs::read_dir(&fixture.stage).unwrap().count(), 0);
    }

    let original = plaintext_pair_with_bar("03system.bin", &system_params_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![system_params_patch_operation("03system.bin", YAML)],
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
