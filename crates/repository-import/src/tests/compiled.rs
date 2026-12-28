//! Scripts and images that are converted while importing.

use moogle_domain::{ArchiveEntryAction, ArchiveEntrySelector, ArchiveFormat, PatchAction};
use std::fs::File;

use super::fixture::{Repository, first_action, open_package, packaged_file, synthetic_rgba_png};

#[test]
fn bdscript_is_compiled_into_a_verified_archive_payload() {
    let repository = Repository::new("title: BDX fixture\ngame: kh2\nassets:\n- name: obj/example.bar\n  method: binarc\n  source:\n  - name: test\n    type: Bdx\n    method: bdscript\n    source:\n    - name: scripts/main.bdscript\n").file("scripts/main.bdscript", b"---\nName: fixture\nWorkSize: 64\nStackSize: 64\nTempSize: 64\nTriggers:\n- Key: 0\n  Addr: entry\n---\n%include \"parts/body.inc\"\n")
        .file("scripts/parts/body.inc", "section .text\nentry:\nret\n");

    let imported = repository.import(None).unwrap();
    let package = open_package(&imported.package_path);
    assert!(matches!(first_action(&package), PatchAction::Transform(_)));

    let payload = packaged_file(&imported.package_path, "content/source/00000000.bin");
    assert_eq!(&payload[..7], b"fixture");
    assert_eq!(&payload[payload.len() - 2..], &0x0089_u16.to_le_bytes());
}

#[test]
fn image_recipes_become_verified_generated_payloads() {
    let png = synthetic_rgba_png();
    let repository = Repository::new("title: Image fixture\ngame: kh2\nassets:\n- name: image/example.imd\n  method: imgd\n  source:\n  - name: images/first.png\n- name: image/example.fac\n  method: fac\n  source:\n  - name: images/first.png\n  - name: images/second.png\n").file("images/first.png", &png).file("images/second.png", &png);

    let imported = repository.import(None).unwrap();
    let package = open_package(&imported.package_path);
    assert_eq!(package.manifest().variants[0].operations.len(), 2);

    let fac = packaged_file(&imported.package_path, "content/source/00000000.bin");
    assert_eq!(&fac[..4], b"IMGD");
    assert_eq!(&fac[0x800..0x804], b"IMGD");
    let image = packaged_file(&imported.package_path, "content/source/00000001.bin");
    moogle_formats_kh2_image::validate_imgd(&image).unwrap();
}

#[test]
fn pc_image_recipe_packages_only_the_declared_high_definition_source() {
    let repository = Repository::new("title: HD image fixture\ngame: kh2\nassets:\n- name: image/example.imd\n  method: imgd\n  source:\n  - name: images/console-fallback.png\n    highdef: images/example-hd.png\n").file("images/example-hd.png", synthetic_rgba_png());

    let imported = repository.import(None).unwrap();
    open_package(&imported.package_path);
    let mut archive = zip::ZipArchive::new(File::open(imported.package_path).unwrap()).unwrap();
    assert!(archive.by_name("content/source/00000000.bin").is_ok());
    assert_eq!(archive.len(), 2);
}

#[test]
fn imgz_recipes_become_indexed_package_transforms() {
    let png = synthetic_rgba_png();
    let repository = Repository::new("title: IMGZ fixture\ngame: kh2\nassets:\n- name: image/example.imz\n  method: imz\n  source:\n  - name: images/first.png\n    index: 1\n  - name: images/second.png\n    index: 0\n- name: obj/example.bar\n  method: binarc\n  source:\n  - name: pics\n    type: imgz\n    method: imgz\n    source:\n    - name: images/first.png\n      index: 0\n").file("images/first.png", &png).file("images/second.png", &png);

    let imported = repository.import(None).unwrap();
    let package = open_package(&imported.package_path);
    let operations = &package.manifest().variants[0].operations;
    assert_eq!(operations.len(), 2);
    let PatchAction::Transform(root) = operations[0].action(&package.manifest().id) else {
        panic!("expected root IMGZ transform");
    };
    assert_eq!(root.format, ArchiveFormat::Imgz);
    assert_eq!(
        root.entries
            .iter()
            .map(|entry| entry.selector.clone())
            .collect::<Vec<_>>(),
        vec![
            ArchiveEntrySelector::Position(1),
            ArchiveEntrySelector::Position(2)
        ]
    );
    let PatchAction::Transform(outer) = operations[1].action(&package.manifest().id) else {
        panic!("expected outer archive transform");
    };
    let ArchiveEntryAction::Transform(nested) = &outer.entries[0].action else {
        panic!("expected nested IMGZ transform");
    };
    assert_eq!(
        outer.entries[0].selector,
        ArchiveEntrySelector::Named {
            kind: 29,
            name: *b"pics"
        }
    );
    assert_eq!(nested.format, ArchiveFormat::Imgz);
}
