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

fn selection_table_fixture() -> Vec<u8> {
    let mut table = vec![0; 8 + 64];
    table[..4].copy_from_slice(&2_u32.to_le_bytes());
    table[4..8].copy_from_slice(&1_u32.to_le_bytes());
    table[8..10].copy_from_slice(&1_u16.to_le_bytes());
    table[10] = 1;
    table[11] = 0;
    table[12..14].copy_from_slice(&2_u16.to_le_bytes());
    table[14..16].copy_from_slice(&10_u16.to_le_bytes());
    table
}

fn selection_patch_operation_from(package: &str, source: &str, yaml: &[u8]) -> PatchOperation {
    let content = ContentRef {
        package: ModId::new(package).unwrap(),
        path: VirtualPath::new(source).unwrap(),
        size: yaml.len() as u64,
        digest: Digest::new(Sha256::digest(yaml).into()),
    };
    PatchOperation {
        source_mod: content.package.clone(),
        target: AssetTarget::Path(VirtualPath::new("14mission.bin").unwrap()),
        action: PatchAction::ListPatch {
            kind: ListPatchKind::Kh2Selection,
            patches: vec![content],
        },
    }
}

#[test]
fn root_selection_patches_compose_install_and_restore_exact_originals() {
    const LOW: &[u8] = b"- Id: 1\n  ChoiceNum: 1\n  ChoiceDefault: 0\n  Choice: [{ Id: 2, MessageId: 100 }]\n  BaseSequence: -1\n  TitleSequence: 13\n  Information: 14\n  EntryId: 15\n  Task: -16\n  PauseMode: 1\n  Flag: 1\n  SoundPause: 19\n  Padding: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]\n";
    const HIGH: &[u8] = b"- Id: 1\n  ChoiceNum: 1\n  ChoiceDefault: 0\n  Choice: [{ Id: 3, MessageId: 200 }]\n  BaseSequence: -2\n  TitleSequence: 14\n  Information: 15\n  EntryId: 16\n  Task: -17\n  PauseMode: 2\n  Flag: 0\n  SoundPause: 20\n  Padding: [1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1]\n";
    const CONTENT: &[(&str, &[u8])] = &[("content/low.yml", LOW), ("content/high.yml", HIGH)];
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("14mission.bin", &selection_table_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![
            selection_patch_operation_from("test.selection-low", "content/low.yml", LOW),
            selection_patch_operation_from("test.selection-high", "content/high.yml", HIGH),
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
    assert_eq!(u16::from_le_bytes(rebuilt[12..14].try_into().unwrap()), 3);
    assert_eq!(u16::from_le_bytes(rebuilt[14..16].try_into().unwrap()), 200);
    assert_eq!(rebuilt[0x27 + 8], 1);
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
fn invalid_root_selection_patch_fails_without_staging_or_game_changes() {
    const YAML: &[u8] = b"- Id: 1\n  ChoiceNum: 5\n";
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("14mission.bin", &selection_table_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![selection_patch_operation_from(
            "test.selection-invalid",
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
