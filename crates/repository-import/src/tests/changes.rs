//! Files that a recipe changes more than once.

use moogle_domain::{ArchiveEntryAction, PatchAction};
use moogle_formats_bar::{
    MotionsetType, Replacement, Selector, create_to_new_file, read_entry_bounded,
};
use std::io::Cursor;

use super::fixture::{Repository, archive_recipe, open_package, packaged_file};

#[test]
fn an_archive_of_the_mod_can_be_changed_afterwards() {
    let folder = tempfile::tempdir().unwrap();
    let model = folder.path().join("model.mdlx");
    let entry = |name: &[u8; 4], bytes: &[u8]| Replacement {
        selector: Selector::Named {
            kind: 4,
            name: *name,
        },
        bytes: bytes.to_vec(),
        insert_if_missing: true,
    };
    let entries = [entry(b"w_ex", b"old model"), entry(b"tim\0", b"texture")];
    create_to_new_file(&model, MotionsetType::Default, &entries, &|| false).unwrap();
    let recipe = |method: &str| {
        format!(
            "title: Sword\ngame: kh2\nassets:\n- name: obj/a.mdlx\n  multi:\n  - name: obj/b.mdlx\n  method: copy\n  source:\n  - name: model.mdlx\n- name: obj/a.mdlx\n  method: binarc\n  source:\n  - name: w_ex\n    type: model\n    method: {method}\n    source:\n    - name: new.model\n      type: trsr\n"
        )
    };
    let repository = |method: &str| {
        Repository::new(&recipe(method))
            .file("model.mdlx", std::fs::read(&model).unwrap())
            .file("new.model", b"new model")
    };
    let sword = repository("copy");
    let imported = sword.import(None).unwrap();
    let package = open_package(&imported.package_path);
    let contents = package.manifest().variants[0]
        .operations
        .iter()
        .map(|operation| match operation.action(&package.manifest().id) {
            PatchAction::Replace(content) => {
                packaged_file(&imported.package_path, content.path.as_str())
            }
            action => panic!("expected a file, found {action:?}"),
        })
        .collect::<Vec<_>>();
    assert_eq!(contents[1], std::fs::read(&model).unwrap());
    let read = |name: &[u8; 4]| {
        let selector = Selector::Named {
            kind: 4,
            name: *name,
        };
        let length = contents[0].len() as u64;
        read_entry_bounded(
            &mut Cursor::new(&contents[0]),
            length,
            selector,
            64,
            &|| false,
        )
        .unwrap()
    };
    assert_eq!(read(b"w_ex"), b"new model");
    assert_eq!(read(b"tim\0"), b"texture");
    // A table needs the original of the game.
    assert!(repository("listpatch").import(None).is_err());
}

#[test]
fn a_text_can_be_changed_by_several_files() {
    let change = |file: &str| {
        format!(
            "- name: msg/us/sys.bar\n  method: binarc\n  source:\n  - name: sys\n    type: list\n    method: kh2msg\n    source:\n    - name: {file}\n      language: en\n"
        )
    };
    let recipe = format!(
        "title: Names\ngame: kh2\nassets:\n{}{}",
        change("one.yml"),
        change("two.yml")
    );
    let package = Repository::new(&recipe)
        .file("one.yml", "- id: 1\n  en: a\n")
        .file("two.yml", "- id: 1\n  en: b\n")
        .package(None);
    assert_eq!(package.manifest().format_version, 5);
    let recipe = archive_recipe(&package);
    let ArchiveEntryAction::MessagePatch { patches, .. } = &recipe.entries[0].action else {
        panic!("expected a change of the texts");
    };
    let sizes = patches.iter().map(|patch| patch.size).collect::<Vec<_>>();
    assert_eq!(sizes.len(), 2);
    assert_ne!(patches[0].digest, patches[1].digest);
}
