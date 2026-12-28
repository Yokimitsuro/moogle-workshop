//! Changes to the entries of an archive.

use moogle_domain::{
    ArchiveEntryAction, ArchiveEntrySelector, ArchiveFormat, AssetTarget, PatchAction,
};

use super::fixture::{Repository, archive_recipe, first_action};

#[test]
fn indexed_archive_copy_becomes_a_verified_native_v2_recipe() {
    let repository = Repository::new("title: Archive fixture\ngame: kh2\nassets:\n- name: obj/example.bar\n  method: binarc\n  source:\n  - index: 2\n    method: copy\n    source:\n    - name: files/replacement.bin\n")
        .file("files/replacement.bin", "synthetic");
    let package = repository.package(None);
    assert_eq!(package.manifest().format_version, 2);
    assert!(matches!(first_action(&package), PatchAction::Transform(_)));
}

#[test]
fn implicit_zero_archive_index_survives_verified_package_translation() {
    let repository = Repository::new("title: Archive fixture\ngame: kh2\nassets:\n- name: obj/example.bar\n  method: binarc\n  source:\n  - method: copy\n    source:\n    - name: files/replacement.bin\n")
        .file("files/replacement.bin", "synthetic");
    let package = repository.package(None);
    let recipe = archive_recipe(&package);
    assert_eq!(
        recipe.entries[0].selector,
        ArchiveEntrySelector::Position(0)
    );
}

#[test]
fn model_archive_copies_become_verified_native_v2_recipes() {
    let repository = Repository::new("title: Model archive fixture\ngame: kh2\nassets:\n- name: obj/example.bar\n  method: binarc\n  source:\n  - name: MDL0\n    type: Model\n    method: copy\n    source:\n    - name: files/model.bin\n  - name: TEX0\n    type: ModelTexture\n    method: copy\n    source:\n    - name: files/texture.bin\n")
        .file("files/model.bin", "model")
        .file("files/texture.bin", "texture");
    let package = repository.package(None);
    let recipe = archive_recipe(&package);
    assert_eq!(
        recipe.entries[0].selector,
        ArchiveEntrySelector::Named {
            kind: 4,
            name: *b"MDL0"
        }
    );
    assert_eq!(
        recipe.entries[1].selector,
        ArchiveEntrySelector::Named {
            kind: 7,
            name: *b"TEX0"
        }
    );
    assert!(
        recipe
            .entries
            .iter()
            .all(|entry| matches!(entry.action, ArchiveEntryAction::Replace(_)))
    );
}

#[test]
fn nested_archives_remain_a_verified_recipe_tree() {
    let repository = Repository::new("title: Nested archive fixture\ngame: kh2\nassets:\n- name: obj/example.bar\n  method: binarc\n  source:\n  - name: NEST\n    type: Binary\n    method: binarc\n    motionsetType: Player\n    source:\n    - name: idle\n      type: Binary\n      method: copy\n      source:\n      - name: files/replacement.bin\n")
        .file("files/replacement.bin", "synthetic");
    let package = repository.package(None);
    let recipe = archive_recipe(&package);
    let ArchiveEntryAction::Transform(nested) = &recipe.entries[0].action else {
        panic!("expected nested archive recipe");
    };
    assert_eq!(nested.format, ArchiveFormat::BarV1Player);
    assert_eq!(
        nested.entries[0].selector,
        ArchiveEntrySelector::Named {
            kind: 1,
            name: *b"idle"
        }
    );
    assert!(matches!(
        nested.entries[0].action,
        ArchiveEntryAction::Replace(_)
    ));
}

#[test]
fn bbs_arc_recipes_become_name_selected_native_transforms() {
    let repository = Repository::new("title: BBS ARC fixture\ngame: bbs\nassets:\n- name: arc/example.arc\n  package: bbs_first\n  method: bbsarc\n  source:\n  - name: first.bin\n    method: copy\n    source:\n    - name: files/first.bin\n  - name: nested.arc\n    method: bbsarc\n    source:\n    - name: child.bin\n      method: copy\n      source:\n      - name: files/nested.bin\n")
        .file("files/first.bin", "first")
        .file("files/nested.bin", "nested");
    let package = repository.package(None);
    let variant = &package.manifest().variants[0];
    assert_eq!(
        variant
            .games
            .iter()
            .map(|game| game.as_str())
            .collect::<Vec<_>>(),
        ["kh-birth-by-sleep-final-mix"]
    );
    let operation = &variant.operations[0];
    assert!(matches!(
        operation.target(),
        AssetTarget::PartitionedPath { partition, path }
            if partition.as_str() == "bbs_first" && path.as_str() == "arc/example.arc"
    ));
    let PatchAction::Transform(recipe) = operation.action(&package.manifest().id) else {
        panic!("expected BBS ARC transform");
    };
    assert_eq!(recipe.format, ArchiveFormat::BbsArc);
    assert_eq!(
        recipe.entries[0].selector,
        ArchiveEntrySelector::Name("first.bin".into())
    );
    let ArchiveEntryAction::Transform(nested) = &recipe.entries[1].action else {
        panic!("expected nested BBS ARC transform");
    };
    assert_eq!(nested.format, ArchiveFormat::BbsArc);
    assert_eq!(
        nested.entries[0].selector,
        ArchiveEntrySelector::Name("child.bin".into())
    );
}
