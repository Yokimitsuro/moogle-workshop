//! Files that are copied to the game.

use moogle_domain::{ArchiveEntryAction, AssetTarget, PatchAction};
use std::fs::File;

use super::fixture::{Repository, open_package};
use crate::error::ImportError;
use crate::files::safe_virtual_path;
use crate::manifest::LegacyManifest;
use crate::package::RECIPE_REVISION;

#[test]
fn parses_the_documented_copy_subset() {
    let yaml = b"title: Example\noriginalAuthor: Tester\ngame: kh1\ndependencies:\nassets:\n- name: remastered/a.bin\n  method: copy\n  source:\n  - name: files/a.bin\n";
    let manifest: LegacyManifest = serde_yaml_ng::from_slice(yaml).unwrap();
    assert_eq!(manifest.assets.len(), 1);
    assert_eq!(manifest.assets[0].method, "copy");
}

#[test]
fn rejects_unsafe_declared_paths() {
    for path in ["../secret", "/absolute", "C:/game", "a//b", "a\\b"] {
        assert!(safe_virtual_path(path).is_err(), "accepted {path}");
    }
}

#[test]
fn multi_copy_package_contains_every_target_and_one_shared_payload() {
    let repository = Repository::new("title: Multi\ngame: kh2\nassets:\n- name: msg/us/data.bin\n  method: copy\n  platform: pc\n  required: true\n  multi:\n  - name: msg/fr/data.bin\n  - name: msg\\sp\\data.bin\n  source:\n  - name: files\\data.bin\n")
        .file("files/data.bin", "synthetic");
    let imported = repository.import(None).unwrap();
    let package = open_package(&imported.package_path);
    assert_eq!(package.manifest().variants[0].operations.len(), 3);
    assert!(
        package.manifest().variants[0]
            .operations
            .iter()
            .all(moogle_mod_package::OperationSpec::target_is_optional)
    );
    let archive = zip::ZipArchive::new(File::open(imported.package_path).unwrap()).unwrap();
    assert_eq!(archive.len(), 2); // manifest plus one shared source
}

#[test]
fn internal_copy_sources_become_content_free_version_four_operations() {
    let repository = Repository::new(
        "title: Original source fixture\ngame: kh2\nassets:\n- name: obj/destination.bin\n  method: copy\n  source:\n  - name: obj/original.bin\n    type: internal\n- name: obj/archive.bar\n  method: binarc\n  source:\n  - name: DATA\n    type: Binary\n    method: copy\n    source:\n    - name: obj/nested-original.bin\n      type: internal\n",
    );

    let package = repository.package(None);
    assert_eq!(package.manifest().format_version, 4);
    let operations = &package.manifest().variants[0].operations;
    assert!(matches!(
        operations[0].action(&package.manifest().id),
        PatchAction::CopyOriginal(AssetTarget::Path(path))
            if path.as_str() == "obj/original.bin"
    ));
    let PatchAction::Transform(recipe) = operations[1].action(&package.manifest().id) else {
        panic!("second operation should be an archive recipe");
    };
    assert!(matches!(
        &recipe.entries[0].action,
        ArchiveEntryAction::CopyOriginal(
            AssetTarget::Path(path)
        ) if path.as_str() == "obj/nested-original.bin"
    ));
}

#[test]
fn a_file_of_the_game_can_be_copied_inside_an_archive_of_birth_by_sleep() {
    let repository = Repository::new(
        "title: Copy\ngame: bbs\nassets:\n- name: arc/menu/menu.arc\n  method: bbsarc\n  source:\n  - name: panel.ctd\n    method: copy\n    source:\n    - name: message/en/panel.ctd\n      type: internal\n",
    );
    let package = repository.package(None);
    let operation = &package.manifest().variants[0].operations[0];
    let PatchAction::Transform(recipe) = operation.action(&package.manifest().id) else {
        panic!("the operation should be an archive recipe");
    };
    assert!(matches!(
        &recipe.entries[0].action,
        ArchiveEntryAction::CopyOriginal(AssetTarget::Path(path))
            if path.as_str() == "message/en/panel.ctd"
    ));
}

#[test]
fn explicit_legacy_package_becomes_a_verified_partitioned_target() {
    let repository = Repository::new("title: Routed fixture\ngame: kh2\nassets:\n- name: menu/us/example.bin\n  package: KH2_FIFTH\n  method: copy\n  source:\n  - name: source.bin\n")
        .file("source.bin", "synthetic");
    let imported = repository.import(None).unwrap();
    assert!(
        imported
            .package_path
            .file_name()
            .unwrap()
            .to_string_lossy()
            .ends_with(&format!("-recipe{RECIPE_REVISION}.khmod"))
    );
    let package = open_package(&imported.package_path);
    assert_eq!(package.manifest().format_version, 2);
    assert!(matches!(
        package.manifest().variants[0].operations[0].target(),
        AssetTarget::PartitionedPath { partition, path }
            if partition.as_str() == "kh2_fifth"
                && path.as_str() == "menu/us/example.bin"
    ));
}

#[test]
fn mixed_recipes_never_create_a_partial_copy_package() {
    let repository = Repository::new(
        "title: Mixed\ngame: kh2\nassets:\n- name: dll/example.dll\n  method: copy\n  source:\n  - name: example.dll\n- name: table.bin\n  method: binarc\n  source:\n  - name: item\n    type: List\n    method: listpatch\n    source:\n    - name: table.yml\n      type: unknown_table\n",
    );
    let result = repository.import(None);
    assert!(matches!(result, Err(ImportError::UnsupportedMethod(_))));
    assert!(repository.has_no_packages());
}
