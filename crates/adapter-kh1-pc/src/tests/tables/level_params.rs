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
use crate::tests::content::Provider;
use crate::tests::fixture::{Kh2Fixture, plaintext_pair_with_bar, put};

fn level_params_table_fixture() -> Vec<u8> {
    let mut table = vec![0_u8; 99 * 12];
    for level in 0..99 {
        for field in 0..6 {
            table[level * 12 + field * 2..level * 12 + field * 2 + 2]
                .copy_from_slice(&((level * 10 + field) as u16).to_le_bytes());
        }
    }
    table
}

fn level_params_bar_fixture() -> Vec<u8> {
    let table = level_params_table_fixture();
    let mut bytes = vec![0; 128 + table.len()];
    bytes[..4].copy_from_slice(b"BAR\x01");
    put(&mut bytes, 4, 1);
    bytes[16..18].copy_from_slice(&2_u16.to_le_bytes());
    bytes[20..24].copy_from_slice(b"lvpm");
    put(&mut bytes, 24, 128);
    put(&mut bytes, 28, table.len() as u32);
    bytes[128..].copy_from_slice(&table);
    bytes
}

fn level_params_patch_operation(path: &str, yaml: &[u8]) -> PatchOperation {
    let content = ContentRef {
        package: ModId::new("test.level-params-patch").unwrap(),
        path: VirtualPath::new("content/lvpm.yml").unwrap(),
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
                    name: *b"lvpm",
                },
                action: ArchiveEntryAction::ListPatch {
                    kind: ListPatchKind::Kh2LevelParams,
                    patches: vec![content],
                },
            }],
        }),
    }
}

#[test]
fn kh2_level_params_patch_installs_and_rolls_back_exactly() {
    const YAML: &[u8] = b"- Level: 2\n  HpMultiplier: 150\n  Strength: 45\n  Experience: 3212\n";
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("00battle.bin", &level_params_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![level_params_patch_operation("00battle.bin", YAML)],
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
            name: *b"lvpm",
        },
        moogle_formats_kh2_list::MAX_TABLE_BYTES,
        &|| false,
    )
    .unwrap();
    assert_eq!(u16::from_le_bytes(table[24..26].try_into().unwrap()), 150);
    assert_eq!(u16::from_le_bytes(table[26..28].try_into().unwrap()), 45);
    assert_eq!(u16::from_le_bytes(table[34..36].try_into().unwrap()), 3212);
    assert_eq!(&table[28..34], &level_params_table_fixture()[28..34]);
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
fn level_params_patch_rejects_wrong_routes_before_staging() {
    const YAML: &[u8] = b"- { Level: 2, Strength: 45 }";
    let fixture = Kh2Fixture::new();
    for mut operation in [
        level_params_patch_operation("03system.bin", YAML),
        level_params_patch_operation("00battle.bin", YAML),
    ] {
        if operation.target == AssetTarget::Path(VirtualPath::new("00battle.bin").unwrap()) {
            let PatchAction::Transform(recipe) = &mut operation.action else {
                unreachable!();
            };
            recipe.entries[0].selector = ArchiveEntrySelector::Named {
                kind: 2,
                name: *b"fmlv",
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
