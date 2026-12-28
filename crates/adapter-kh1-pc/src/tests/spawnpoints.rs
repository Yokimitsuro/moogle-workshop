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

use super::content::Provider;
use super::fixture::{Kh2Fixture, plaintext_pair_with_bar, put};

fn spawnpoint_bar_fixture() -> Vec<u8> {
    let original_spawn = [2, 0, 0, 0, 0, 0, 0, 0];
    let mut bytes = vec![0; 128 + original_spawn.len()];
    bytes[..4].copy_from_slice(b"BAR\x01");
    put(&mut bytes, 4, 1);
    bytes[16..18].copy_from_slice(&12_u16.to_le_bytes());
    bytes[20..24].copy_from_slice(b"b_40");
    put(&mut bytes, 24, 128);
    put(&mut bytes, 28, original_spawn.len() as u32);
    bytes[128..].copy_from_slice(&original_spawn);
    bytes
}

fn spawnpoint_operation(path: &str, yaml: &[u8]) -> PatchOperation {
    let content = ContentRef {
        package: ModId::new("test.spawnpoint").unwrap(),
        path: VirtualPath::new("content/spawnpoint.yml").unwrap(),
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
                    kind: 12,
                    name: *b"b_40",
                },
                action: ArchiveEntryAction::SpawnPoint { source: content },
            }],
        }),
    }
}

#[test]
fn spawnpoint_is_compiled_inside_bar_installed_and_rolled_back() {
    const YAML: &[u8] = b"- Type: 1\n  Id: 20\n  Entities:\n  - ObjectId: 570\n    PositionX: -370\n    PositionY: -410\n    PositionZ: 870\n";
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("kh2_room0.ard", &spawnpoint_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![spawnpoint_operation("kh2_room0.ard", YAML)],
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
    let spawn = read_entry_bounded(
        &mut Cursor::new(rebuilt),
        rebuilt_len,
        BarSelector::Named {
            kind: 12,
            name: *b"b_40",
        },
        moogle_formats_kh2_spawnpoint::MAX_SPAWNPOINT_BYTES,
        &|| false,
    )
    .unwrap();
    assert_eq!(
        spawn,
        moogle_formats_kh2_spawnpoint::compile_spawnpoint(YAML, &|| false).unwrap()
    );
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
fn spawnpoint_signals_install_and_roll_back_exactly() {
    const YAML: &[u8] = b"- Signals: [{ SignalId: 4660, Argument: 22136, Action: 9 }]\n";
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("kh2_room0.ard", &spawnpoint_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![spawnpoint_operation("kh2_room0.ard", YAML)],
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
    let mut rebuilt = Vec::new();
    bundle
        .copy_plaintext_base(&mut pkg, &mut rebuilt, &mut |_, _| true)
        .unwrap();
    let rebuilt_len = rebuilt.len() as u64;
    let spawn = read_entry_bounded(
        &mut Cursor::new(rebuilt),
        rebuilt_len,
        BarSelector::Named {
            kind: 12,
            name: *b"b_40",
        },
        moogle_formats_kh2_spawnpoint::MAX_SPAWNPOINT_BYTES,
        &|| false,
    )
    .unwrap();
    assert_eq!(
        spawn,
        moogle_formats_kh2_spawnpoint::compile_spawnpoint(YAML, &|| false).unwrap()
    );
    assert_eq!(&spawn[52..56], &[0x34, 0x12, 0x78, 0x56]);
    assert_eq!(&spawn[56..60], &[9, 0, 0, 0]);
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
