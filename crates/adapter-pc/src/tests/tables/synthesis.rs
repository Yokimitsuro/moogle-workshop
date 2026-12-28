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

pub(crate) fn synthesis_recipe_table_fixture() -> Vec<u8> {
    let mut table = vec![0_u8; 16 + 32];
    put(&mut table, 0, 0x4552_494d);
    put(&mut table, 4, 2);
    put(&mut table, 8, 1);
    table[16..18].copy_from_slice(&7_u16.to_le_bytes());
    table[18] = 1;
    table[19] = 2;
    table[20..22].copy_from_slice(&100_u16.to_le_bytes());
    table
}

fn synthesis_recipe_bar_fixture() -> Vec<u8> {
    let table = synthesis_recipe_table_fixture();
    let mut bytes = vec![0; 128 + table.len()];
    bytes[..4].copy_from_slice(b"BAR\x01");
    put(&mut bytes, 4, 1);
    bytes[16..18].copy_from_slice(&45_u16.to_le_bytes());
    bytes[20..24].copy_from_slice(b"reci");
    put(&mut bytes, 24, 128);
    put(&mut bytes, 28, table.len() as u32);
    bytes[128..].copy_from_slice(&table);
    bytes
}

fn synthesis_recipe_patch_operation(yaml: &[u8]) -> PatchOperation {
    let content = ContentRef {
        package: ModId::new("test.synthesis-recipe").unwrap(),
        path: VirtualPath::new("content/recipe.yml").unwrap(),
        size: yaml.len() as u64,
        digest: Digest::new(Sha256::digest(yaml).into()),
    };
    PatchOperation {
        source_mod: content.package.clone(),
        target: AssetTarget::Path(VirtualPath::new("mixdata.bar").unwrap()),
        action: PatchAction::Transform(ArchiveRecipe {
            format: ArchiveFormat::BarV1,
            entries: vec![ArchiveEntryRecipe {
                selector: ArchiveEntrySelector::Named {
                    kind: 45,
                    name: *b"reci",
                },
                action: ArchiveEntryAction::ListPatch {
                    kind: ListPatchKind::Kh2SynthesisRecipe,
                    patches: vec![content],
                },
            }],
        }),
    }
}

pub(crate) fn root_synthesis_recipe_patch_operation(yaml: &[u8]) -> PatchOperation {
    let content = ContentRef {
        package: ModId::new("test.root-synthesis-recipe").unwrap(),
        path: VirtualPath::new("content/recipe.yml").unwrap(),
        size: yaml.len() as u64,
        digest: Digest::new(Sha256::digest(yaml).into()),
    };
    PatchOperation {
        source_mod: content.package.clone(),
        target: AssetTarget::Path(VirtualPath::new("synthesis.bin").unwrap()),
        action: PatchAction::ListPatch {
            kind: ListPatchKind::Kh2SynthesisRecipe,
            patches: vec![content],
        },
    }
}

#[test]
fn kh2_synthesis_recipe_installs_and_rolls_back_exactly() {
    const YAML: &[u8] = b"- Id: 7\n  Unlock: FreeDevelopment3\n  Rank: 9\n  Item: 321\n";
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("mixdata.bar", &synthesis_recipe_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(fixture.id, vec![synthesis_recipe_patch_operation(YAML)]).unwrap();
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
            kind: 45,
            name: *b"reci",
        },
        moogle_formats_kh2_list::MAX_TABLE_BYTES,
        &|| false,
    )
    .unwrap();
    assert_eq!(u16::from_le_bytes(table[16..18].try_into().unwrap()), 7);
    assert_eq!(table[18], 3);
    assert_eq!(table[19], 9);
    assert_eq!(u16::from_le_bytes(table[20..22].try_into().unwrap()), 321);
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
fn kh2_root_synthesis_recipe_installs_and_rolls_back_exactly() {
    const YAML: &[u8] = b"- Id: 7\n  Unlock: FreeDevelopment3\n  Rank: 9\n  Item: 321\n";
    let fixture = Kh2Fixture::new();
    let original_table = synthesis_recipe_table_fixture();
    let original = plaintext_pair_with_bar("synthesis.bin", &original_table);
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![root_synthesis_recipe_patch_operation(YAML)],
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
    let mut table = Vec::new();
    bundle
        .copy_plaintext_base(&mut pkg, &mut table, &mut |_, _| true)
        .unwrap();
    assert_eq!(u16::from_le_bytes(table[16..18].try_into().unwrap()), 7);
    assert_eq!(table[18], 3);
    assert_eq!(table[19], 9);
    assert_eq!(u16::from_le_bytes(table[20..22].try_into().unwrap()), 321);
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
fn synthesis_patch_rejects_wrong_target_and_selector() {
    const YAML: &[u8] = b"- { Id: 7, Item: 321 }";
    let fixture = Kh2Fixture::new();
    let mut wrong_target = synthesis_recipe_patch_operation(YAML);
    wrong_target.target = AssetTarget::Path(VirtualPath::new("03system.bin").unwrap());
    let mut wrong_selector = synthesis_recipe_patch_operation(YAML);
    let PatchAction::Transform(recipe) = &mut wrong_selector.action else {
        unreachable!();
    };
    recipe.entries[0].selector = ArchiveEntrySelector::Named {
        kind: 45,
        name: *b"cond",
    };
    for operation in [wrong_target, wrong_selector] {
        let plan = PatchPlan::new(fixture.id, vec![operation]).unwrap();
        assert!(matches!(
            fixture.adapter().validate_plan(&plan, &mut |_| true),
            Err(Error::Unsupported(_))
        ));
        assert_eq!(fs::read_dir(&fixture.stage).unwrap().count(), 0);
    }
}
