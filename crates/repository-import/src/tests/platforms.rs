//! Mods for PC and PS2 at the same time.

use moogle_domain::{AssetTarget, VirtualPath};

use super::fixture::{Repository, write_legacy_zip};
use crate::archive::inspect_legacy_archive_with_progress;

#[test]
fn pc_review_excludes_ps2_only_targets_scripts_and_recipe_warnings() {
    let source = tempfile::tempdir().unwrap();
    let staging = tempfile::tempdir().unwrap();
    let archive = source.path().join("platforms.zip");
    write_legacy_zip(
        &archive,
        &[
            (
                "mod.yml",
                b"title: Platform review fixture\ngame: kh2\nassets:\n- name: remastered/pc.bin\n  method: copy\n  platform: both\n  source:\n  - name: files/pc.bin\n- name: scripts/ignored.lua\n  method: unsupported-ps2-recipe\n  platform: ps2\n  source:\n  - name: absent.lua\n",
            ),
            ("files/pc.bin", b"synthetic payload"),
        ],
    );

    let prepared =
        inspect_legacy_archive_with_progress(&archive, staging.path(), &|_, _, _| {}).unwrap();
    let review = prepared.review();
    assert!(review.can_import);
    assert_eq!(review.files, ["remastered/pc.bin"]);
    assert!(review.scripts.is_empty());
    assert_eq!(review.disabled_optional_assets, 0);
    assert!(
        review
            .warnings
            .iter()
            .all(|warning| !warning.contains("unsupported-ps2-recipe"))
    );
}

#[test]
fn pc_import_accepts_both_and_ignores_ps2_only_recipes() {
    let repository = Repository::new("title: Platform fixture\ngame: kh2\nassets:\n- name: remastered/pc.bin\n  method: copy\n  platform: both\n  source:\n  - name: pc.bin\n- name: ignored.bin\n  method: unsupported-ps2-recipe\n  platform: ps2\n  source:\n  - name: absent.bin\n")
        .file("pc.bin", "pc payload");

    let package = repository.package(None);
    let operations = &package.manifest().variants[0].operations;
    assert_eq!(operations.len(), 1);
    assert_eq!(
        operations[0].target(),
        AssetTarget::Path(VirtualPath::new("remastered/pc.bin").unwrap())
    );
}

#[test]
fn japanese_scenes_are_left_out_with_a_warning() {
    let source = tempfile::tempdir().unwrap();
    let staging = tempfile::tempdir().unwrap();
    let archive = source.path().join("scenes.zip");
    write_legacy_zip(
        &archive,
        &[
            (
                "mod.yml",
                b"title: Scenes\ngame: kh2\nassets:\n- name: msg/jp/al.bar\n  method: binarc\n  source:\n  - name: al\n    type: list\n    method: kh2msg\n    source: [{ name: al.yml, language: je }]\n- name: msg/us/al.bar\n  method: binarc\n  source:\n  - name: al\n    type: list\n    method: kh2msg\n    source: [{ name: al.yml, language: en }]\n",
            ),
            ("al.yml", b"- id: 1\n  je: a\n  en: a\n"),
        ],
    );
    let prepared =
        inspect_legacy_archive_with_progress(&archive, staging.path(), &|_, _, _| {}).unwrap();
    let review = prepared.review();
    assert!(review.can_import);
    assert_eq!(review.files, ["msg/us/al.bar"]);
    assert!(review.warnings.iter().any(|text| text.contains("japon")));
}
