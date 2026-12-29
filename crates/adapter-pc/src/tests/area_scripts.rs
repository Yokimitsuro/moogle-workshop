use moogle_domain::{
    ArchiveEntryAction, ArchiveEntryRecipe, ArchiveEntrySelector, ArchiveFormat, ArchiveRecipe,
    AssetTarget, ContentRef, Digest, ModId, PatchAction, PatchOperation, PatchPlan, VirtualPath,
};
use moogle_formats_bar::{Selector as BarSelector, read_entry_bounded};
use moogle_formats_pc_package::{Bundle, Index};
use moogle_transaction::{FileInstaller, InstallControl};
use sha2::{Digest as _, Sha256};
use std::fs;
use std::fs::File;
use std::io::Cursor;

use super::content::{PathProvider, Provider};
use super::fixture::{Kh2Fixture, plaintext_pair_with_bar, put};

fn area_script_bar_fixture() -> Vec<u8> {
    let original_script = [
        1, 0, 8, 0, 0xaa, 0xbb, 0xcc, 0xdd, 2, 0, 4, 0, 0xff, 0xff, 0, 0,
    ];
    let mut bytes = vec![0; 128 + original_script.len()];
    bytes[..4].copy_from_slice(b"BAR\x01");
    put(&mut bytes, 4, 1);
    bytes[16..18].copy_from_slice(&13_u16.to_le_bytes());
    bytes[20..24].copy_from_slice(b"evt\0");
    put(&mut bytes, 24, 128);
    put(&mut bytes, 28, original_script.len() as u32);
    bytes[128..].copy_from_slice(&original_script);
    bytes
}

fn area_script_operation(path: &str, script: &[u8]) -> PatchOperation {
    area_script_operation_from(path, "test.area-script", "content/area-script.asm", script)
}

fn area_script_operation_from(
    path: &str,
    package: &str,
    source: &str,
    script: &[u8],
) -> PatchOperation {
    let content = ContentRef {
        package: ModId::new(package).unwrap(),
        path: VirtualPath::new(source).unwrap(),
        size: script.len() as u64,
        digest: Digest::new(Sha256::digest(script).into()),
    };
    PatchOperation {
        source_mod: content.package.clone(),
        target: AssetTarget::Path(VirtualPath::new(path).unwrap()),
        action: PatchAction::Transform(ArchiveRecipe {
            format: ArchiveFormat::BarV1,
            entries: vec![ArchiveEntryRecipe {
                selector: ArchiveEntrySelector::Named {
                    kind: 13,
                    name: *b"evt\0",
                },
                action: ArchiveEntryAction::AreaDataScript {
                    sources: vec![content],
                },
            }],
        }),
    }
}

#[test]
fn a_script_that_the_map_does_not_have_is_added() {
    const SCRIPT: &[u8] = b"Program 3\nBgm Default Default\n";
    let fixture = Kh2Fixture::new();
    let (hed, pkg) = plaintext_pair_with_bar("kh2_room0.ard", &area_script_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), hed).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), pkg).unwrap();
    let mut operation = area_script_operation("kh2_room0.ard", SCRIPT);
    let PatchAction::Transform(recipe) = &mut operation.action else {
        unreachable!()
    };
    let selector = ArchiveEntrySelector::Named {
        kind: 13,
        name: *b"btl\0",
    };
    recipe.entries[0].selector = selector;
    let plan = PatchPlan::new(fixture.id, vec![operation]).unwrap();
    fixture
        .adapter()
        .prepare(&plan, &Provider(SCRIPT), &fixture.stage, &mut |_| true)
        .unwrap();
}

#[test]
fn area_script_is_patched_inside_bar_installed_and_rolled_back() {
    const SCRIPT: &[u8] = b"Program 2\nMapVisibility 0xffffffff 1\nIf Entrance 5\n StatusFlag5\n\nProgram 3\nBgm Default Default\n";
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("kh2_room0.ard", &area_script_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![area_script_operation("kh2_room0.ard", SCRIPT)],
    )
    .unwrap();
    let prepared = fixture
        .adapter()
        .prepare(&plan, &Provider(SCRIPT), &fixture.stage, &mut |_| true)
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
    let script = read_entry_bounded(
        &mut Cursor::new(rebuilt),
        rebuilt_len,
        BarSelector::Named {
            kind: 13,
            name: *b"evt\0",
        },
        moogle_formats_kh2_areascript::MAX_AREA_SCRIPT_BYTES,
        &|| false,
    )
    .unwrap();
    assert_eq!(&script[..8], &[1, 0, 8, 0, 0xaa, 0xbb, 0xcc, 0xdd]);
    assert_eq!(u16::from_le_bytes([script[8], script[9]]), 2);
    assert_eq!(&script[12..16], &[1, 0, 2, 0]);
    assert_eq!(&script[16..24], &[0xff, 0xff, 0xff, 0xff, 1, 0, 0, 0]);
    assert_eq!(&script[24..28], &[0x1c, 0, 2, 0]);
    assert_eq!(u16::from_le_bytes([script[36], script[37]]), 3);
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
fn unsupported_area_script_fails_before_installation_changes() {
    const SCRIPT: &[u8] = b"Program 2\nUnsupportedCommand 7\n";
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("kh2_room0.ard", &area_script_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![area_script_operation("kh2_room0.ard", SCRIPT)],
    )
    .unwrap();

    assert!(
        fixture
            .adapter()
            .prepare(&plan, &Provider(SCRIPT), &fixture.stage, &mut |_| true)
            .is_err()
    );
    assert_eq!(fs::read_dir(&fixture.stage).unwrap().count(), 0);
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn area_scripts_compose_low_to_high_precedence() {
    const LOW: &[u8] = b"Program 2\nMapScript 3\n";
    const HIGH: &[u8] = b"Program 2\nMapScript 9\n";
    const CONTENT: &[(&str, &[u8])] = &[("content/low.asm", LOW), ("content/high.asm", HIGH)];
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("kh2_room0.ard", &area_script_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![
            area_script_operation_from("kh2_room0.ard", "test.area-low", "content/low.asm", LOW),
            area_script_operation_from("kh2_room0.ard", "test.area-high", "content/high.asm", HIGH),
        ],
    )
    .unwrap();
    let prepared = fixture
        .adapter()
        .prepare(&plan, &PathProvider(CONTENT), &fixture.stage, &mut |_| true)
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
    let script = read_entry_bounded(
        &mut Cursor::new(rebuilt),
        rebuilt_len,
        BarSelector::Named {
            kind: 13,
            name: *b"evt\0",
        },
        moogle_formats_kh2_areascript::MAX_AREA_SCRIPT_BYTES,
        &|| false,
    )
    .unwrap();
    assert_eq!(&script[16..20], &[9, 0, 0, 0]);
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
