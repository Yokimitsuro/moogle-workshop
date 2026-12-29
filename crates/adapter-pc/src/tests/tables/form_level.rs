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

fn form_level_table_fixture() -> Vec<u8> {
    let mut table = vec![0_u8; 8 + 2 * 8];
    table[..4].copy_from_slice(&2_u32.to_le_bytes());
    table[4..8].copy_from_slice(&2_u32.to_le_bytes());
    table[8] = 0x11;
    table[9] = 0x13;
    table[10..12].copy_from_slice(&100_u16.to_le_bytes());
    table[12..16].copy_from_slice(&200_i32.to_le_bytes());
    table[16] = 0x25;
    table[17] = 0x40;
    table[18..20].copy_from_slice(&300_u16.to_le_bytes());
    table[20..24].copy_from_slice(&400_i32.to_le_bytes());
    table
}

fn form_level_bar_fixture() -> Vec<u8> {
    let table = form_level_table_fixture();
    let mut bytes = vec![0; 128 + table.len()];
    bytes[..4].copy_from_slice(b"BAR\x01");
    put(&mut bytes, 4, 1);
    bytes[16..18].copy_from_slice(&2_u16.to_le_bytes());
    bytes[20..24].copy_from_slice(b"fmlv");
    put(&mut bytes, 24, 128);
    put(&mut bytes, 28, table.len() as u32);
    bytes[128..].copy_from_slice(&table);
    bytes
}

fn form_level_patch_operation_from(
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
                    name: *b"fmlv",
                },
                action: ArchiveEntryAction::ListPatch {
                    kind: ListPatchKind::Kh2FormLevel,
                    patches: vec![content],
                },
            }],
        }),
    }
}

#[test]
fn kh2_form_level_patches_compose_install_and_roll_back_exactly() {
    const LOWER: &[u8] = b"Valor:\n- FormId: 1\n  FormLevel: 1\n  GrowthAbilityLevel: 2\n  Ability: 500\n  Experience: 600\n";
    const HIGHER: &[u8] = b"Valor:\n- FormId: 1\n  FormLevel: 1\n  Ability: 700\n";
    const CONTENT: &[(&str, &[u8])] = &[
        ("content/fmlv-lower.yml", LOWER),
        ("content/fmlv-higher.yml", HIGHER),
    ];
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("00battle.bin", &form_level_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![
            form_level_patch_operation_from(
                "00battle.bin",
                "test.form-level-lower",
                "content/fmlv-lower.yml",
                LOWER,
            ),
            form_level_patch_operation_from(
                "00battle.bin",
                "test.form-level-higher",
                "content/fmlv-higher.yml",
                HIGHER,
            ),
        ],
    )
    .unwrap();
    let prepared = fixture
        .adapter()
        .prepare(&plan, &PathProvider(CONTENT), &fixture.stage, &mut |_| true)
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
            name: *b"fmlv",
        },
        moogle_formats_kh2_list::MAX_TABLE_BYTES,
        &|| false,
    )
    .unwrap();
    assert_eq!(table[9], 0x12);
    assert_eq!(u16::from_le_bytes(table[10..12].try_into().unwrap()), 700);
    assert_eq!(i32::from_le_bytes(table[12..16].try_into().unwrap()), 600);
    assert_eq!(&table[16..24], &form_level_table_fixture()[16..24]);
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
fn form_level_patch_rejects_wrong_routes_or_invalid_yaml_before_staging() {
    const YAML: &[u8] = b"Valor: [{ FormId: 1, FormLevel: 1, Ability: 700 }]";
    let fixture = Kh2Fixture::new();
    for mut operation in [
        form_level_patch_operation_from(
            "03system.bin",
            "test.form-level-target",
            "content/fmlv.yml",
            YAML,
        ),
        form_level_patch_operation_from(
            "00battle.bin",
            "test.form-level-selector",
            "content/fmlv.yml",
            YAML,
        ),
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

    let original = plaintext_pair_with_bar("00battle.bin", &form_level_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    const INVALID: &[u8] = b"Final: [{ FormId: 4, FormLevel: 1, Ability: 1 }]";
    let plan = PatchPlan::new(
        fixture.id,
        vec![form_level_patch_operation_from(
            "00battle.bin",
            "test.form-level-invalid",
            "content/invalid.yml",
            INVALID,
        )],
    )
    .unwrap();
    assert!(
        fixture
            .adapter()
            .prepare(&plan, &Provider(INVALID), &fixture.stage, &mut |_| true)
            .is_err()
    );
    assert_eq!(fs::read_dir(&fixture.stage).unwrap().count(), 0);
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}
