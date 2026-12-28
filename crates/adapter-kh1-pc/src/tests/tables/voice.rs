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

fn voice_table_fixture() -> Vec<u8> {
    let mut table = vec![0_u8; 36];
    put(&mut table, 0, 1);
    put(&mut table, 4, 2);
    for (offset, character, priority, reserved, first_voice) in
        [(8, 1_u8, 1_u8, 0xaa_u8, -1_i8), (22, 2, 2, 0xbb, 5)]
    {
        table[offset] = character;
        table[offset + 1] = 26;
        table[offset + 2] = priority;
        table[offset + 3] = reserved;
        for index in 0..5 {
            table[offset + 4 + index * 2] = (first_voice + index as i8) as u8;
            table[offset + 5 + index * 2] = (10 + index as i8) as u8;
        }
    }
    table
}

fn voice_bar_fixture() -> Vec<u8> {
    let table = voice_table_fixture();
    let mut bytes = vec![0; 128 + table.len()];
    bytes[..4].copy_from_slice(b"BAR\x01");
    put(&mut bytes, 4, 1);
    bytes[16..18].copy_from_slice(&2_u16.to_le_bytes());
    bytes[20..24].copy_from_slice(b"vtbl");
    put(&mut bytes, 24, 128);
    put(&mut bytes, 28, table.len() as u32);
    bytes[128..].copy_from_slice(&table);
    bytes
}

fn voice_patch_operation(path: &str, yaml: &[u8]) -> PatchOperation {
    voice_patch_operation_from(path, "test.voice-patch", "content/vtbl.yml", yaml)
}

fn voice_patch_operation_from(
    path: &str,
    package: &str,
    source: &str,
    yaml: &[u8],
) -> PatchOperation {
    let content = ContentRef {
        package: ModId::new(package).unwrap(),
        path: VirtualPath::new(source).unwrap(),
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
                    name: *b"vtbl",
                },
                action: ArchiveEntryAction::ListPatch {
                    kind: ListPatchKind::Kh2Voice,
                    patches: vec![content],
                },
            }],
        }),
    }
}

#[test]
fn kh2_voice_patch_installs_and_rolls_back_exactly() {
    const YAML: &[u8] = b"- { Id: 26, CharacterId: 2, Priority: 99, Voices: [{ VsbIndex: 5, Weight: 100 }, { VsbIndex: -1, Weight: 0 }, { VsbIndex: -1, Weight: 0 }, { VsbIndex: -1, Weight: 0 }, { VsbIndex: 6, Weight: 5 }] }";
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("00battle.bin", &voice_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![voice_patch_operation("00battle.bin", YAML)],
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
    let table = read_entry_bounded(
        &mut Cursor::new(rebuilt),
        rebuilt_len,
        BarSelector::Named {
            kind: 2,
            name: *b"vtbl",
        },
        moogle_formats_kh2_list::MAX_TABLE_BYTES,
        &|| false,
    )
    .unwrap();
    assert_eq!(table[24], 99);
    assert_eq!(table[25], 0xbb);
    assert_eq!(&table[26..36], &[5, 100, 255, 0, 255, 0, 255, 0, 6, 5]);
    assert_eq!(&table[8..22], &voice_table_fixture()[8..22]);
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
fn kh2_voice_patches_compose_low_to_high_precedence() {
    const LOWER: &[u8] = b"- { Id: 26, CharacterId: 2, Priority: 40, Reserved: 41 }";
    const HIGHER: &[u8] = b"- { Id: 26, CharacterId: 2, Priority: 50 }";
    const CONTENT: &[(&str, &[u8])] = &[
        ("content/vtbl-lower.yml", LOWER),
        ("content/vtbl-higher.yml", HIGHER),
    ];
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("00battle.bin", &voice_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![
            voice_patch_operation_from(
                "00battle.bin",
                "test.voice-lower",
                "content/vtbl-lower.yml",
                LOWER,
            ),
            voice_patch_operation_from(
                "00battle.bin",
                "test.voice-higher",
                "content/vtbl-higher.yml",
                HIGHER,
            ),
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
    let table = read_entry_bounded(
        &mut Cursor::new(rebuilt),
        rebuilt_len,
        BarSelector::Named {
            kind: 2,
            name: *b"vtbl",
        },
        moogle_formats_kh2_list::MAX_TABLE_BYTES,
        &|| false,
    )
    .unwrap();
    assert_eq!(table[24], 50);
    assert_eq!(table[25], 41);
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
fn voice_patch_rejects_wrong_routes_and_cancellation_before_staging() {
    const YAML: &[u8] = b"- { Id: 26, CharacterId: 1, Priority: 2 }";
    let fixture = Kh2Fixture::new();
    for mut operation in [
        voice_patch_operation("03system.bin", YAML),
        voice_patch_operation("00battle.bin", YAML),
    ] {
        if operation.target == AssetTarget::Path(VirtualPath::new("00battle.bin").unwrap()) {
            let PatchAction::Transform(recipe) = &mut operation.action else {
                unreachable!();
            };
            recipe.entries[0].selector = ArchiveEntrySelector::Named {
                kind: 2,
                name: *b"limt",
            };
        }
        let plan = PatchPlan::new(fixture.id, vec![operation]).unwrap();
        assert!(matches!(
            fixture.adapter().validate_plan(&plan, &mut |_| true),
            Err(Error::Unsupported(_))
        ));
        assert_eq!(fs::read_dir(&fixture.stage).unwrap().count(), 0);
    }

    let original = plaintext_pair_with_bar("00battle.bin", &voice_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![voice_patch_operation("00battle.bin", YAML)],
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
