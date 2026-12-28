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

fn area_info_table_fixture() -> Vec<u8> {
    const WORLD_COUNT: usize = 19;
    const HEADER_BYTES: usize = 8 + WORLD_COUNT * 4;
    const ENTRY_BYTES: usize = 64;
    let mut table = vec![0_u8; HEADER_BYTES + 2 * ENTRY_BYTES];
    put(&mut table, 0, 1);
    put(&mut table, 4, WORLD_COUNT as u32);
    let mut offset = HEADER_BYTES;
    for world in 0..WORLD_COUNT {
        let pointer = 8 + world * 4;
        let count = usize::from(world == 1 || world == 2);
        table[pointer..pointer + 2].copy_from_slice(&(count as u16).to_le_bytes());
        table[pointer + 2..pointer + 4].copy_from_slice(&(offset as u16).to_le_bytes());
        if count == 1 {
            put(&mut table, offset, 1);
            put(&mut table, offset + 8, 100 + world as u32);
            offset += ENTRY_BYTES;
        }
    }
    table
}

fn area_info_bar_fixture() -> Vec<u8> {
    let table = area_info_table_fixture();
    let mut bytes = vec![0; 128 + table.len()];
    bytes[..4].copy_from_slice(b"BAR\x01");
    put(&mut bytes, 4, 1);
    bytes[16..18].copy_from_slice(&2_u16.to_le_bytes());
    bytes[20..24].copy_from_slice(b"arif");
    put(&mut bytes, 24, 128);
    put(&mut bytes, 28, table.len() as u32);
    bytes[128..].copy_from_slice(&table);
    bytes
}

fn area_info_patch_operation_from(package: &str, source: &str, yaml: &[u8]) -> PatchOperation {
    let content = ContentRef {
        package: ModId::new(package).unwrap(),
        path: VirtualPath::new(source).unwrap(),
        size: yaml.len() as u64,
        digest: Digest::new(Sha256::digest(yaml).into()),
    };
    PatchOperation {
        source_mod: content.package.clone(),
        target: AssetTarget::Path(VirtualPath::new("03system.bin").unwrap()),
        action: PatchAction::Transform(ArchiveRecipe {
            format: ArchiveFormat::BarV1,
            entries: vec![ArchiveEntryRecipe {
                selector: ArchiveEntrySelector::Named {
                    kind: 2,
                    name: *b"arif",
                },
                action: ArchiveEntryAction::ListPatch {
                    kind: ListPatchKind::Kh2AreaInfo,
                    patches: vec![content],
                },
            }],
        }),
    }
}

#[test]
fn kh2_area_info_patches_compose_install_and_roll_back_exactly() {
    const LOWER: &[u8] = b"End of Sea:\n  0:\n    Voice: 30\n    SoundEffectBank1: 300\n";
    const HIGHER: &[u8] = b"EndOfSea:\n  0:\n    Voice: 40\n";
    const CONTENT: &[(&str, &[u8])] = &[
        ("content/arif-lower.yml", LOWER),
        ("content/arif-higher.yml", HIGHER),
    ];
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("03system.bin", &area_info_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![
            area_info_patch_operation_from("test.arif-lower", "content/arif-lower.yml", LOWER),
            area_info_patch_operation_from("test.arif-higher", "content/arif-higher.yml", HIGHER),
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
            name: *b"arif",
        },
        moogle_formats_kh2_list::MAX_TABLE_BYTES,
        &|| false,
    )
    .unwrap();
    let expected = moogle_formats_kh2_list::patch_area_info_table(
        &moogle_formats_kh2_list::patch_area_info_table(&area_info_table_fixture(), LOWER, &|| {
            false
        })
        .unwrap(),
        HIGHER,
        &|| false,
    )
    .unwrap();
    assert_eq!(table, expected);
    let end_of_sea = u16::from_le_bytes(table[14..16].try_into().unwrap()) as usize;
    assert_eq!(
        u16::from_le_bytes(table[end_of_sea + 48..end_of_sea + 50].try_into().unwrap()),
        40
    );
    assert_eq!(
        u32::from_le_bytes(table[end_of_sea + 8..end_of_sea + 12].try_into().unwrap()),
        300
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
fn area_info_patch_rejects_wrong_routes_and_cancellation_before_staging() {
    const YAML: &[u8] = b"End of Sea:\n  0:\n    Voice: 1\n";
    let fixture = Kh2Fixture::new();
    let mut wrong_target =
        area_info_patch_operation_from("test.arif-target", "content/arif.yml", YAML);
    wrong_target.target = AssetTarget::Path(VirtualPath::new("00battle.bin").unwrap());
    let mut wrong_selector =
        area_info_patch_operation_from("test.arif-selector", "content/arif.yml", YAML);
    let PatchAction::Transform(recipe) = &mut wrong_selector.action else {
        unreachable!();
    };
    recipe.entries[0].selector = ArchiveEntrySelector::Named {
        kind: 2,
        name: *b"xxxx",
    };
    let inner = area_info_patch_operation_from("test.arif-nested", "content/arif.yml", YAML);
    let PatchAction::Transform(inner_recipe) = inner.action else {
        unreachable!();
    };
    let nested = PatchOperation {
        source_mod: inner.source_mod,
        target: inner.target,
        action: PatchAction::Transform(ArchiveRecipe {
            format: ArchiveFormat::BarV1,
            entries: vec![ArchiveEntryRecipe {
                selector: ArchiveEntrySelector::Named {
                    kind: 1,
                    name: *b"nest",
                },
                action: ArchiveEntryAction::Transform(Box::new(inner_recipe)),
            }],
        }),
    };
    for operation in [wrong_target, wrong_selector, nested] {
        let plan = PatchPlan::new(fixture.id, vec![operation]).unwrap();
        assert!(matches!(
            fixture.adapter().validate_plan(&plan, &mut |_| true),
            Err(Error::Unsupported(_))
        ));
        assert_eq!(fs::read_dir(&fixture.stage).unwrap().count(), 0);
    }

    let original = plaintext_pair_with_bar("03system.bin", &area_info_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![area_info_patch_operation_from(
            "test.arif-cancel",
            "content/arif.yml",
            YAML,
        )],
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
