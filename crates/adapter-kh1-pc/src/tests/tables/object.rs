use moogle_domain::{
    AssetTarget, ContentRef, Digest, ListPatchKind, ModId, PatchAction, PatchOperation, PatchPlan,
    VirtualPath,
};
use moogle_formats_pc_package::{Bundle, Index};
use moogle_transaction::{FileInstaller, InstallControl};
use sha2::{Digest as _, Sha256};
use std::fs;
use std::fs::File;
use std::io::Cursor;

use crate::tests::content::{PathProvider, Provider};
use crate::tests::fixture::{Kh2Fixture, plaintext_pair_with_bar};

fn object_table_fixture() -> Vec<u8> {
    let mut table = vec![0; 112];
    table[..4].copy_from_slice(&3_u32.to_le_bytes());
    table[4..8].copy_from_slice(&1_u32.to_le_bytes());
    table[8..12].copy_from_slice(&1_u32.to_le_bytes());
    table[12] = 4;
    table[16..21].copy_from_slice(b"MODEL");
    table
}

fn object_patch_operation_from(package: &str, source: &str, yaml: &[u8]) -> PatchOperation {
    let content = ContentRef {
        package: ModId::new(package).unwrap(),
        path: VirtualPath::new(source).unwrap(),
        size: yaml.len() as u64,
        digest: Digest::new(Sha256::digest(yaml).into()),
    };
    PatchOperation {
        source_mod: content.package.clone(),
        target: AssetTarget::Path(VirtualPath::new("00objentry.bin").unwrap()),
        action: PatchAction::ListPatch {
            kind: ListPatchKind::Kh2ObjectEntry,
            patches: vec![content],
        },
    }
}

#[test]
fn root_object_patches_compose_install_and_restore_exact_originals() {
    const LOW: &[u8] = b"1: { ModelName: LOW }";
    const HIGH: &[u8] = b"1: { AnimationName: HIGH }";
    const CONTENT: &[(&str, &[u8])] = &[("content/low.yml", LOW), ("content/high.yml", HIGH)];
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("00objentry.bin", &object_table_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![
            object_patch_operation_from("test.object-low", "content/low.yml", LOW),
            object_patch_operation_from("test.object-high", "content/high.yml", HIGH),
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
    assert_eq!(&rebuilt[16..19], b"LOW");
    assert_eq!(&rebuilt[48..52], b"HIGH");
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
fn invalid_root_object_patch_fails_without_staging_or_game_changes() {
    const YAML: &[u8] = b"1: { UnknownField: true }";
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("00objentry.bin", &object_table_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![object_patch_operation_from(
            "test.object-invalid",
            "content/invalid.yml",
            YAML,
        )],
    )
    .unwrap();
    assert!(
        fixture
            .adapter()
            .prepare(&plan, &Provider(YAML), &fixture.stage, &mut |_| true)
            .is_err()
    );
    assert_eq!(fs::read_dir(&fixture.stage).unwrap().count(), 0);
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}
