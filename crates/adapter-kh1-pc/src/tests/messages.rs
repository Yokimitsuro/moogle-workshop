use moogle_domain::{
    ArchiveEntryAction, ArchiveEntryRecipe, ArchiveEntrySelector, ArchiveFormat, ArchiveRecipe,
    AssetTarget, ContentRef, Digest, MessageLanguage, MessagePatchKind, ModId, PatchAction,
    PatchOperation, PatchPlan, VirtualPath,
};
use moogle_formats_bar::{Selector as BarSelector, read_entry_bounded};
use moogle_formats_pc_package::{Bundle, Index};
use moogle_transaction::{FileInstaller, InstallControl};
use sha2::{Digest as _, Sha256};
use std::fs;
use std::fs::File;
use std::io::Cursor;

use super::content::{PathProvider, Provider};
use super::fixture::{Kh2Fixture, encoded_pair_with_bar, plaintext_pair_with_bar, put};

fn message_list_fixture() -> Vec<u8> {
    vec![1, 0, 0, 0, 1, 0, 0, 0, 0x10, 0, 0, 0, 16, 0, 0, 0, 0x2e, 0]
}

fn message_bar_fixture() -> Vec<u8> {
    let messages = message_list_fixture();
    let mut bytes = vec![0; 128 + messages.len()];
    bytes[..4].copy_from_slice(b"BAR\x01");
    put(&mut bytes, 4, 1);
    bytes[16..18].copy_from_slice(&2_u16.to_le_bytes());
    bytes[20..24].copy_from_slice(b"sys\0");
    put(&mut bytes, 24, 128);
    put(&mut bytes, 28, messages.len() as u32);
    bytes[128..].copy_from_slice(&messages);
    bytes
}

fn message_patch_operation(path: &str, yaml: &[u8]) -> PatchOperation {
    message_patch_operation_with_language(path, yaml, MessageLanguage::English)
}

fn message_patch_operation_with_language(
    path: &str,
    yaml: &[u8],
    language: MessageLanguage,
) -> PatchOperation {
    let mut operation =
        message_patch_operation_from(path, "test.message-patch", "content/messages.yml", yaml);
    let PatchAction::Transform(recipe) = &mut operation.action else {
        unreachable!("message patch helper always creates an archive recipe");
    };
    let ArchiveEntryAction::MessagePatch { kind, .. } = &mut recipe.entries[0].action else {
        unreachable!("message patch helper always creates a message action");
    };
    *kind = MessagePatchKind::Kh2System { language };
    operation
}

fn message_patch_operation_from(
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
                    name: *b"sys\0",
                },
                action: ArchiveEntryAction::MessagePatch {
                    kind: MessagePatchKind::Kh2System {
                        language: MessageLanguage::English,
                    },
                    patches: vec![content],
                },
            }],
        }),
    }
}

#[test]
fn message_patch_is_staged_inside_bar_and_never_changes_game_before_install() {
    let f = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("msg/us/sys.bar", &message_bar_fixture());
    fs::write(f.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(f.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let yaml = b"- id: 0x10\n  en: Hello\n- id: 0x20\n  en: New\n";
    let plan = PatchPlan::new(f.id, vec![message_patch_operation("msg/us/sys.bar", yaml)]).unwrap();
    let prepared = f
        .adapter()
        .prepare(&plan, &Provider(yaml), &f.stage, &mut |_| true)
        .unwrap();
    assert_eq!(
        fs::read(f.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    let hed = fs::read(f.game.join("Image/dt/kh2_first.hed")).unwrap();
    let mut pkg = File::open(f.game.join("Image/dt/kh2_first.pkg")).unwrap();
    let index = Index::read(&mut Cursor::new(hed), pkg.metadata().unwrap().len()).unwrap();
    let bundle = Bundle::read(&mut pkg, &index.entries()[0]).unwrap();
    let mut rebuilt = Vec::new();
    bundle
        .copy_plaintext_base(&mut pkg, &mut rebuilt, &mut |_, _| true)
        .unwrap();
    let messages = read_entry_bounded(
        &mut Cursor::new(&rebuilt),
        rebuilt.len() as u64,
        BarSelector::Named {
            kind: 2,
            name: *b"sys\0",
        },
        moogle_formats_kh2_message::MAX_MESSAGE_FILE_BYTES,
        &|| false,
    )
    .unwrap();
    assert_eq!(u32::from_le_bytes(messages[4..8].try_into().unwrap()), 2);
    assert_eq!(
        u32::from_le_bytes(messages[8..12].try_into().unwrap()),
        0x10
    );
    assert_eq!(
        u32::from_le_bytes(messages[16..20].try_into().unwrap()),
        0x20
    );
    drop(pkg);
    drop(prepared);

    FileInstaller::open_existing(&f.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(f.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn message_patch_decodes_encoded_base_and_restores_exact_originals() {
    let fixture = Kh2Fixture::new();
    let original = encoded_pair_with_bar("msg/us/sys.bar", &message_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let yaml = b"- id: 0x10\n  en: Encoded\n- id: 0x20\n  en: Added\n";
    let plan = PatchPlan::new(
        fixture.id,
        vec![message_patch_operation("msg/us/sys.bar", yaml)],
    )
    .unwrap();
    let prepared = fixture
        .adapter()
        .prepare(&plan, &Provider(yaml), &fixture.stage, &mut |_| true)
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
    assert_eq!(bundle.base_storage_code(), -2);
    let mut rebuilt = Vec::new();
    bundle
        .copy_decoded_base(&mut pkg, &mut rebuilt, &mut |_, _| true)
        .unwrap();
    let messages = read_entry_bounded(
        &mut Cursor::new(&rebuilt),
        rebuilt.len() as u64,
        BarSelector::Named {
            kind: 2,
            name: *b"sys\0",
        },
        moogle_formats_kh2_message::MAX_MESSAGE_FILE_BYTES,
        &|| false,
    )
    .unwrap();
    assert_eq!(u32::from_le_bytes(messages[4..8].try_into().unwrap()), 2);
    assert_eq!(
        u32::from_le_bytes(messages[8..12].try_into().unwrap()),
        0x10
    );
    assert_eq!(
        u32::from_le_bytes(messages[16..20].try_into().unwrap()),
        0x20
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
fn japanese_message_patch_installs_and_rolls_back_transactionally() {
    const YAML: &[u8] = "- id: 0x10\n  jp: ロビー珍何係\n".as_bytes();
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("msg/jp/sys.bar", &message_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![message_patch_operation_with_language(
            "msg/jp/sys.bar",
            YAML,
            MessageLanguage::Japanese,
        )],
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
    let messages = read_entry_bounded(
        &mut Cursor::new(rebuilt),
        rebuilt_len,
        BarSelector::Named {
            kind: 2,
            name: *b"sys\0",
        },
        moogle_formats_kh2_message::MAX_MESSAGE_FILE_BYTES,
        &|| false,
    )
    .unwrap();
    assert_eq!(
        &messages[16..],
        &[
            0x19, 0x0a, 0x19, 0x1e, 0x55, 0x1a, 0x00, 0x1b, 0x00, 0x1c, 0x00, 0x00
        ]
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
fn message_patches_compose_low_to_high_precedence() {
    const LOWER: &[u8] = b"- id: 0x10\n  en: Lower\n- id: 0x20\n  en: Added\n";
    const HIGHER: &[u8] = b"- id: 0x10\n  en: Higher\n";
    const CONTENT: &[(&str, &[u8])] =
        &[("content/lower.yml", LOWER), ("content/higher.yml", HIGHER)];
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("msg/us/sys.bar", &message_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![
            message_patch_operation_from(
                "msg/us/sys.bar",
                "test.message-lower",
                "content/lower.yml",
                LOWER,
            ),
            message_patch_operation_from(
                "msg/us/sys.bar",
                "test.message-higher",
                "content/higher.yml",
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
    let messages = read_entry_bounded(
        &mut Cursor::new(rebuilt),
        rebuilt_len,
        BarSelector::Named {
            kind: 2,
            name: *b"sys\0",
        },
        moogle_formats_kh2_message::MAX_MESSAGE_FILE_BYTES,
        &|| false,
    )
    .unwrap();
    assert_eq!(u32::from_le_bytes(messages[4..8].try_into().unwrap()), 2);
    let first_offset = u32::from_le_bytes(messages[12..16].try_into().unwrap()) as usize;
    let second_offset = u32::from_le_bytes(messages[20..24].try_into().unwrap()) as usize;
    assert_eq!(messages[first_offset], 0x35); // uppercase H from the higher patch
    assert_eq!(messages[second_offset], 0x2e); // uppercase A retained from lower patch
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
