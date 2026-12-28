use moogle_domain::{AssetTarget, PatchPlan, VirtualPath};
use moogle_formats_pc_package::{Bundle, Index};
use moogle_transaction::{FileInstaller, InstallControl};
use std::fs;
use std::fs::File;
use std::io::Cursor;

use super::content::PathProvider;
use super::fixture::{Fixture, Kh2Fixture, kh1_ard_fixture, plaintext_pair_with_bar};
use super::operations::ard_resource_patch_operation;
use crate::error::Error;

#[test]
fn kh1_ard_resource_patches_compose_install_and_restore_exact_originals() {
    const LOW: &[u8] = b"0: first.mdls\n";
    const HIGH: &[u8] = b"0: final.mdls\n1: final.mset\n";
    const CONTENT: &[(&str, &[u8])] =
        &[("content/z-first.yml", LOW), ("content/a-second.yml", HIGH)];
    let fixture = Fixture::new();
    let original = plaintext_pair_with_bar("room0.ard", &kh1_ard_fixture());
    fs::write(fixture.game.join("Image/dt/kh1_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh1_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![ard_resource_patch_operation("test.ard", CONTENT)],
    )
    .unwrap();
    let prepared = fixture
        .adapter()
        .prepare(&plan, &PathProvider(CONTENT), &fixture.stage, &mut |_| true)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh1_first.pkg")).unwrap(),
        original.1
    );
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    let hed = fs::read(fixture.game.join("Image/dt/kh1_first.hed")).unwrap();
    let mut pkg = File::open(fixture.game.join("Image/dt/kh1_first.pkg")).unwrap();
    let index = Index::read(&mut Cursor::new(hed), pkg.metadata().unwrap().len()).unwrap();
    let bundle = Bundle::read(&mut pkg, &index.entries()[0]).unwrap();
    let mut rebuilt = Vec::new();
    bundle
        .copy_plaintext_base(&mut pkg, &mut rebuilt, &mut |_, _| true)
        .unwrap();
    assert_eq!(&rebuilt[160..170], b"final.mdls");
    assert_eq!(&rebuilt[192..202], b"final.mset");
    assert!(rebuilt[170..192].iter().all(|byte| *byte == 0));
    assert_eq!(&rebuilt[224..], &kh1_ard_fixture()[224..]);
    drop(pkg);
    drop(prepared);

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh1_first.hed")).unwrap(),
        original.0
    );
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh1_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn kh1_ard_resource_rejects_wrong_game_and_target_before_staging() {
    const YAML: &[u8] = b"0: final.mdls\n";
    let kh1 = Fixture::new();
    let mut wrong_target = ard_resource_patch_operation("test.ard", &[("content/edit.yml", YAML)]);
    wrong_target.target = AssetTarget::Path(VirtualPath::new("room0.bin").unwrap());
    let kh1_plan = PatchPlan::new(kh1.id, vec![wrong_target]).unwrap();
    assert!(matches!(
        kh1.adapter().validate_plan(&kh1_plan, &mut |_| true),
        Err(Error::Unsupported(_))
    ));
    assert_eq!(fs::read_dir(&kh1.stage).unwrap().count(), 0);

    let kh2 = Kh2Fixture::new();
    let kh2_plan = PatchPlan::new(
        kh2.id,
        vec![ard_resource_patch_operation(
            "test.ard",
            &[("content/edit.yml", YAML)],
        )],
    )
    .unwrap();
    assert!(matches!(
        kh2.adapter().validate_plan(&kh2_plan, &mut |_| true),
        Err(Error::Unsupported(_))
    ));
    assert_eq!(fs::read_dir(&kh2.stage).unwrap().count(), 0);
}
