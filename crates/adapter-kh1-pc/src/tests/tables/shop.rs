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

fn shop_table_fixture() -> Vec<u8> {
    let mut table = Vec::new();
    table.extend_from_slice(b"TZSH");
    table.extend_from_slice(&7_u16.to_le_bytes());
    table.extend_from_slice(&1_u16.to_le_bytes());
    table.extend_from_slice(&1_u16.to_le_bytes());
    table.extend_from_slice(&1_u16.to_le_bytes());
    table.extend_from_slice(&52_u32.to_le_bytes());
    let mut shop = [0_u8; 24];
    shop[16..18].copy_from_slice(&1_u16.to_le_bytes());
    shop[18] = 3;
    table.extend_from_slice(&shop);
    let mut inventory = [0_u8; 8];
    inventory[..2].copy_from_slice(&u16::MAX.to_le_bytes());
    inventory[2..4].copy_from_slice(&1_u16.to_le_bytes());
    table.extend_from_slice(&inventory);
    table.extend_from_slice(&10_u16.to_le_bytes());
    table.extend_from_slice(&[0, 0]);
    table.extend_from_slice(&10_u16.to_le_bytes());
    table
}

fn shop_bar_fixture() -> Vec<u8> {
    let table = shop_table_fixture();
    let mut bytes = vec![0; 128 + table.len()];
    bytes[..4].copy_from_slice(b"BAR\x01");
    put(&mut bytes, 4, 1);
    bytes[16..18].copy_from_slice(&2_u16.to_le_bytes());
    bytes[20..24].copy_from_slice(b"shop");
    put(&mut bytes, 24, 128);
    put(&mut bytes, 28, table.len() as u32);
    bytes[128..].copy_from_slice(&table);
    bytes
}

fn shop_patch_operation(path: &str, yaml: &[u8]) -> PatchOperation {
    let content = ContentRef {
        package: ModId::new("test.shop-patch").unwrap(),
        path: VirtualPath::new("content/shop.yml").unwrap(),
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
                    name: *b"shop",
                },
                action: ArchiveEntryAction::ListPatch {
                    kind: ListPatchKind::Kh2Shop,
                    patches: vec![content],
                },
            }],
        }),
    }
}

#[test]
fn kh2_shop_patch_is_installed_and_rolled_back_exactly() {
    const YAML: &[u8] = b"ProductEntryHelpers:\n- { ProductIndex: 0, ItemID: 67 }\nValidProductEntryHelpers:\n- { ProductIndex: 0, ItemID: 67 }\n";
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("03system.bin", &shop_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan =
        PatchPlan::new(fixture.id, vec![shop_patch_operation("03system.bin", YAML)]).unwrap();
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
            name: *b"shop",
        },
        moogle_formats_kh2_list::MAX_TABLE_BYTES,
        &|| false,
    )
    .unwrap();
    assert_eq!(u16::from_le_bytes(table[48..50].try_into().unwrap()), 67);
    assert_eq!(u16::from_le_bytes(table[52..54].try_into().unwrap()), 67);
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
fn shop_list_patch_rejects_the_wrong_container_or_selector_before_staging() {
    const YAML: &[u8] = b"ProductEntryHelpers: [{ ProductIndex: 0, ItemID: 67 }]";
    let fixture = Kh2Fixture::new();
    for mut operation in [
        shop_patch_operation("system.bin", YAML),
        shop_patch_operation("03system.bin", YAML),
    ] {
        if let PatchAction::Transform(recipe) = &mut operation.action
            && operation.target == AssetTarget::Path(VirtualPath::new("03system.bin").unwrap())
        {
            recipe.entries[0].selector = ArchiveEntrySelector::Named {
                kind: 2,
                name: *b"item",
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
