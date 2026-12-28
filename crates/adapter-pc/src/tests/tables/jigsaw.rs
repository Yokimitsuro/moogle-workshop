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

fn jigsaw_table_fixture() -> Vec<u8> {
    let mut table = vec![0; 8 + 10];
    table[..4].copy_from_slice(&2_u32.to_le_bytes());
    table[4..8].copy_from_slice(&1_u32.to_le_bytes());
    table[8..18].copy_from_slice(&[1, 1, 100, 0, 2, 3, 4, 5, 6, 0]);
    table
}

fn jigsaw_patch_operation_from(package: &str, source: &str, yaml: &[u8]) -> PatchOperation {
    let content = ContentRef {
        package: ModId::new(package).unwrap(),
        path: VirtualPath::new(source).unwrap(),
        size: yaml.len() as u64,
        digest: Digest::new(Sha256::digest(yaml).into()),
    };
    PatchOperation {
        source_mod: content.package.clone(),
        target: AssetTarget::Path(VirtualPath::new("15jigsaw.bin").unwrap()),
        action: PatchAction::ListPatch {
            kind: ListPatchKind::Kh2Jigsaw,
            patches: vec![content],
        },
    }
}

#[test]
fn root_jigsaw_patches_compose_install_and_restore_exact_originals() {
    const LOW: &[u8] = b"- Picture: Heart\n  Part: 1\n  Text: 200\n  World: Agrabah\n";
    const HIGH: &[u8] = b"- Picture: Heart\n  Part: 1\n  Text: 300\n  World: The World That Never Was\n- Picture: Sunset\n  Part: 2\n  Text: 400\n";
    const CONTENT: &[(&str, &[u8])] = &[("content/low.yml", LOW), ("content/high.yml", HIGH)];
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("15jigsaw.bin", &jigsaw_table_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![
            jigsaw_patch_operation_from("test.jigsaw-low", "content/low.yml", LOW),
            jigsaw_patch_operation_from("test.jigsaw-high", "content/high.yml", HIGH),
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
    assert_eq!(u32::from_le_bytes(rebuilt[4..8].try_into().unwrap()), 2);
    assert_eq!(&rebuilt[8..13], &[1, 1, 44, 1, 18]);
    assert_eq!(&rebuilt[18..23], &[5, 2, 144, 1, 0]);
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
fn invalid_or_cancelled_root_jigsaw_patch_fails_without_staging_or_game_changes() {
    const INVALID: &[u8] = b"- Picture: Unknown\n  Part: 1\n";
    const VALID: &[u8] = b"- Picture: Heart\n  Part: 1\n  Text: 200\n";
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("15jigsaw.bin", &jigsaw_table_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let invalid_plan = PatchPlan::new(
        fixture.id,
        vec![jigsaw_patch_operation_from(
            "test.jigsaw-invalid",
            "content/invalid.yml",
            INVALID,
        )],
    )
    .unwrap();
    assert!(
        fixture
            .adapter()
            .prepare(
                &invalid_plan,
                &Provider(INVALID),
                &fixture.stage,
                &mut |_| true
            )
            .is_err()
    );
    let cancelled_plan = PatchPlan::new(
        fixture.id,
        vec![jigsaw_patch_operation_from(
            "test.jigsaw-cancelled",
            "content/valid.yml",
            VALID,
        )],
    )
    .unwrap();
    assert!(
        fixture
            .adapter()
            .prepare(
                &cancelled_plan,
                &Provider(VALID),
                &fixture.stage,
                &mut |_| false
            )
            .is_err()
    );
    assert_eq!(fs::read_dir(&fixture.stage).unwrap().count(), 0);
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}
