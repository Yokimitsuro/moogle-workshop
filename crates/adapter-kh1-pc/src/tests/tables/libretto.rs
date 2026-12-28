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

fn libretto_table_fixture() -> Vec<u8> {
    let mut table = Vec::new();
    table.extend_from_slice(&3_u32.to_le_bytes());
    table.extend_from_slice(&1_u32.to_le_bytes());
    table.extend_from_slice(&10_u16.to_le_bytes());
    table.extend_from_slice(&2_u16.to_le_bytes());
    table.extend_from_slice(&16_u32.to_le_bytes());
    table.extend_from_slice(&0_u32.to_le_bytes());
    table
}

fn libretto_bar_fixture() -> Vec<u8> {
    let table = libretto_table_fixture();
    let mut bytes = vec![0; 128 + table.len()];
    bytes[..4].copy_from_slice(b"BAR\x01");
    put(&mut bytes, 4, 1);
    bytes[16..18].copy_from_slice(&2_u16.to_le_bytes());
    bytes[20..24].copy_from_slice(b"hb\0\0");
    put(&mut bytes, 24, 128);
    put(&mut bytes, 28, table.len() as u32);
    bytes[128..].copy_from_slice(&table);
    bytes
}

fn libretto_patch_operation(path: &str, yaml: &[u8]) -> PatchOperation {
    let content = ContentRef {
        package: ModId::new("test.libretto-patch").unwrap(),
        path: VirtualPath::new("content/libretto.yml").unwrap(),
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
                    name: [b'h', b'b', 0, 0],
                },
                action: ArchiveEntryAction::ListPatch {
                    kind: ListPatchKind::Kh2Libretto,
                    patches: vec![content],
                },
            }],
        }),
    }
}

#[test]
fn kh2_libretto_patch_is_installed_and_rolled_back_exactly() {
    const YAML: &[u8] = b"- { TalkMessageId: 0x1301, Type: 2, Contents: [{ CodeType: 1, Unknown: 1, TextId: 0x5501 }] }";
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("libretto-hb.bar", &libretto_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![libretto_patch_operation("libretto-hb.bar", YAML)],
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
            name: [b'h', b'b', 0, 0],
        },
        moogle_formats_kh2_list::MAX_TABLE_BYTES,
        &|| false,
    )
    .unwrap();
    assert_eq!(u32::from_le_bytes(table[4..8].try_into().unwrap()), 2);
    assert_eq!(&table[16..20], &[0x01, 0x13, 2, 0]);
    assert_eq!(u32::from_le_bytes(table[20..24].try_into().unwrap()), 28);
    assert_eq!(&table[28..36], &[1, 0, 1, 0, 0x01, 0x55, 0, 0]);
    assert_eq!(&table[36..40], &[0; 4]);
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
fn libretto_patch_rejects_a_mismatched_world_or_selector_before_staging() {
    const YAML: &[u8] = b"- { TalkMessageId: 0x1301, Type: 2, Contents: [] }";
    let fixture = Kh2Fixture::new();
    for mut operation in [
        libretto_patch_operation("libretto-tt.bar", YAML),
        libretto_patch_operation("libretto-hb.bin", YAML),
        libretto_patch_operation("libretto-hb.bar", YAML),
    ] {
        if let PatchAction::Transform(recipe) = &mut operation.action
            && operation.target == AssetTarget::Path(VirtualPath::new("libretto-hb.bar").unwrap())
        {
            recipe.entries[0].selector = ArchiveEntrySelector::Named {
                kind: 2,
                name: [b't', b't', 0, 0],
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
