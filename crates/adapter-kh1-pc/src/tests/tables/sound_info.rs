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

fn sound_info_table_fixture() -> Vec<u8> {
    const ENTRY_BYTES: usize = 24;
    let mut table = vec![0_u8; 4 + ENTRY_BYTES * 2];
    put(&mut table, 0, 2);
    for record in 0..2 {
        for word in 0..ENTRY_BYTES / 2 {
            let offset = 4 + record * ENTRY_BYTES + word * 2;
            table[offset..offset + 2]
                .copy_from_slice(&(record as u16 * 100 + word as u16).to_le_bytes());
        }
    }
    table
}

fn sound_info_bar_fixture() -> Vec<u8> {
    let table = sound_info_table_fixture();
    let mut bytes = vec![0; 128 + table.len()];
    bytes[..4].copy_from_slice(b"BAR\x01");
    put(&mut bytes, 4, 1);
    bytes[16..18].copy_from_slice(&2_u16.to_le_bytes());
    bytes[20..24].copy_from_slice(b"zz\0\0");
    put(&mut bytes, 24, 128);
    put(&mut bytes, 28, table.len() as u32);
    bytes[128..].copy_from_slice(&table);
    bytes
}

fn sound_info_patch_operation_from(package: &str, source: &str, yaml: &[u8]) -> PatchOperation {
    let content = ContentRef {
        package: ModId::new(package).unwrap(),
        path: VirtualPath::new(source).unwrap(),
        size: yaml.len() as u64,
        digest: Digest::new(Sha256::digest(yaml).into()),
    };
    PatchOperation {
        source_mod: content.package.clone(),
        target: AssetTarget::Path(VirtualPath::new("12soundinfo.bar").unwrap()),
        action: PatchAction::Transform(ArchiveRecipe {
            format: ArchiveFormat::BarV1,
            entries: vec![ArchiveEntryRecipe {
                selector: ArchiveEntrySelector::Named {
                    kind: 2,
                    name: *b"zz\0\0",
                },
                action: ArchiveEntryAction::ListPatch {
                    kind: ListPatchKind::Kh2SoundInfo,
                    patches: vec![content],
                },
            }],
        }),
    }
}

#[test]
fn kh2_sound_info_patches_compose_install_and_roll_back_exactly() {
    const LOWER: &[u8] = b"- { Index: 1, Reverb: 111, Rate: 112 }";
    const HIGHER: &[u8] = b"- { Index: 1, Reverb: 222 }";
    const CONTENT: &[(&str, &[u8])] = &[
        ("content/sound-lower.yml", LOWER),
        ("content/sound-higher.yml", HIGHER),
    ];
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("12soundinfo.bar", &sound_info_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![
            sound_info_patch_operation_from("test.sound-lower", "content/sound-lower.yml", LOWER),
            sound_info_patch_operation_from(
                "test.sound-higher",
                "content/sound-higher.yml",
                HIGHER,
            ),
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
            name: *b"zz\0\0",
        },
        moogle_formats_kh2_list::MAX_TABLE_BYTES,
        &|| false,
    )
    .unwrap();
    let offset = 4 + 24;
    assert_eq!(
        u16::from_le_bytes(table[offset..offset + 2].try_into().unwrap()),
        222
    );
    assert_eq!(
        u16::from_le_bytes(table[offset + 2..offset + 4].try_into().unwrap()),
        112
    );
    assert_eq!(
        &table[offset + 4..],
        &sound_info_table_fixture()[offset + 4..]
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
fn sound_info_patch_rejects_wrong_routes_and_cancellation_before_staging() {
    const YAML: &[u8] = b"- { Index: 0, Rate: 7 }";
    let fixture = Kh2Fixture::new();
    let mut wrong_target =
        sound_info_patch_operation_from("test.sound-target", "content/sound.yml", YAML);
    wrong_target.target = AssetTarget::Path(VirtualPath::new("00battle.bin").unwrap());
    let mut wrong_selector =
        sound_info_patch_operation_from("test.sound-selector", "content/sound.yml", YAML);
    let PatchAction::Transform(recipe) = &mut wrong_selector.action else {
        unreachable!();
    };
    recipe.entries[0].selector = ArchiveEntrySelector::Named {
        kind: 2,
        name: *b"xx\0\0",
    };
    let inner = sound_info_patch_operation_from("test.sound-nested", "content/sound.yml", YAML);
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

    let original = plaintext_pair_with_bar("12soundinfo.bar", &sound_info_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![sound_info_patch_operation_from(
            "test.sound-cancel",
            "content/sound.yml",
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
