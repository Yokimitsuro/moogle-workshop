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

fn local_set_table_fixture() -> Vec<u8> {
    vec![1, 0, 0, 0, 2, 0, 0, 0, 0x33, 0, 9, 0, 0x40, 0, 0x10, 0]
}

fn local_set_bar_fixture() -> Vec<u8> {
    let table = local_set_table_fixture();
    let mut bytes = vec![0; 128 + table.len()];
    bytes[..4].copy_from_slice(b"BAR\x01");
    put(&mut bytes, 4, 5);
    let record = 16 + 4 * 16;
    bytes[record..record + 2].copy_from_slice(&2_u16.to_le_bytes());
    bytes[record + 4..record + 8].copy_from_slice(b"locs");
    put(&mut bytes, record + 8, 128);
    put(&mut bytes, record + 12, table.len() as u32);
    bytes[128..].copy_from_slice(&table);
    bytes
}

fn local_set_patch_operation(path: &str, yaml: &[u8]) -> PatchOperation {
    let content = ContentRef {
        package: ModId::new("test.local-set-patch").unwrap(),
        path: VirtualPath::new("content/localset.yml").unwrap(),
        size: yaml.len() as u64,
        digest: Digest::new(Sha256::digest(yaml).into()),
    };
    PatchOperation {
        source_mod: content.package.clone(),
        target: AssetTarget::Path(VirtualPath::new(path).unwrap()),
        action: PatchAction::Transform(ArchiveRecipe {
            format: ArchiveFormat::BarV1,
            entries: vec![ArchiveEntryRecipe {
                selector: ArchiveEntrySelector::Position(4),
                action: ArchiveEntryAction::ListPatch {
                    kind: ListPatchKind::Kh2LocalSet,
                    patches: vec![content],
                },
            }],
        }),
    }
}

#[test]
fn kh2_local_set_patch_is_installed_and_rolled_back_exactly() {
    const YAML: &[u8] =
        b"- { ProgramId: 0x40, MapNumber: 7 }\n- { ProgramId: 0x1301, MapNumber: 1 }\n";
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("07localset.bin", &local_set_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![local_set_patch_operation("07localset.bin", YAML)],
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
        BarSelector::Position(4),
        moogle_formats_kh2_list::MAX_TABLE_BYTES,
        &|| false,
    )
    .unwrap();
    assert_eq!(u32::from_le_bytes(table[4..8].try_into().unwrap()), 3);
    assert_eq!(&table[12..16], &[0x40, 0, 7, 0]);
    assert_eq!(&table[16..20], &[0x01, 0x13, 1, 0]);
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
fn local_set_list_patch_rejects_the_wrong_container_or_selector_before_staging() {
    const YAML: &[u8] = b"- { ProgramId: 0x1301, MapNumber: 1 }";
    let fixture = Kh2Fixture::new();
    for mut operation in [
        local_set_patch_operation("kh2_room0.ard", YAML),
        local_set_patch_operation("07localset.bin", YAML),
    ] {
        if let PatchAction::Transform(recipe) = &mut operation.action
            && operation.target == AssetTarget::Path(VirtualPath::new("07localset.bin").unwrap())
        {
            recipe.entries[0].selector = ArchiveEntrySelector::Position(3);
        }
        let plan = PatchPlan::new(fixture.id, vec![operation]).unwrap();
        assert!(matches!(
            fixture.adapter().validate_plan(&plan, &mut |_| true),
            Err(Error::Unsupported(_))
        ));
        assert_eq!(fs::read_dir(&fixture.stage).unwrap().count(), 0);
    }
}
