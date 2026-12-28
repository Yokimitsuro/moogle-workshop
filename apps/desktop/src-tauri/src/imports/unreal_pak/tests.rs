use moogle_adapter_unreal_pak::{BBS_02_GAME, KH3_GAME};
use moogle_mod_package::{ModPackage, PackageLimits};
use std::fs::{self, File};
use std::io::Write;
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

use super::hash::hash_file;
use super::{inspect_source, wrap, wrap_local};

#[test]
fn wrapper_is_native_verified_and_game_specific() {
    let temp = tempfile::tempdir().unwrap();
    let source = temp.path().join("Example.PAK");
    fs::write(&source, b"synthetic opaque pak").unwrap();
    let digest = hash_file(&source).unwrap();
    let wrapped = wrap(
        &source,
        &digest,
        20,
        "https://mods.example/Example.PAK",
        BBS_02_GAME,
        temp.path(),
        &|_, _| {},
    )
    .unwrap();
    let package = ModPackage::open(&wrapped.path, &PackageLimits::default()).unwrap();
    package.verify_all().unwrap();
    let manifest = package.manifest();
    assert_eq!(manifest.name, "Example");
    assert_eq!(manifest.variants[0].games[0].as_str(), BBS_02_GAME);
    assert_eq!(manifest.variants[0].editions[0].as_str(), "pc-hd-2.8");
}

#[test]
fn zip_bundle_wraps_every_pak_and_ignores_documentation() {
    let temp = tempfile::tempdir().unwrap();
    let source = temp.path().join("bundle.zip");
    let file = File::create(&source).unwrap();
    let mut archive = ZipWriter::new(file);
    archive
        .start_file("first.pak", SimpleFileOptions::default())
        .unwrap();
    archive.write_all(b"first").unwrap();
    archive
        .start_file("nested/second.PAK", SimpleFileOptions::default())
        .unwrap();
    archive.write_all(b"second").unwrap();
    archive
        .start_file("README.txt", SimpleFileOptions::default())
        .unwrap();
    archive.write_all(b"documentation").unwrap();
    archive.finish().unwrap();

    let review = inspect_source(&source, &|_, _| {}).unwrap();
    assert_eq!(review.files.len(), 2);
    let wrapped = wrap_local(
        &source,
        &review.source_sha256,
        KH3_GAME,
        temp.path(),
        &|_, _| {},
    )
    .unwrap();
    let package = ModPackage::open(&wrapped.path, &PackageLimits::default()).unwrap();
    package.verify_all().unwrap();
    assert_eq!(package.manifest().variants[0].operations.len(), 2);
}

#[test]
fn zip_with_legacy_manifest_is_not_reinterpreted_as_a_pak_bundle() {
    let temp = tempfile::tempdir().unwrap();
    let source = temp.path().join("legacy.zip");
    let file = File::create(&source).unwrap();
    let mut archive = ZipWriter::new(file);
    archive
        .start_file("mod.yml", SimpleFileOptions::default())
        .unwrap();
    archive.write_all(b"title: legacy").unwrap();
    archive
        .start_file("payload.pak", SimpleFileOptions::default())
        .unwrap();
    archive.write_all(b"opaque").unwrap();
    archive.finish().unwrap();
    assert!(inspect_source(&source, &|_, _| {}).is_err());
}

#[test]
fn zip_bundle_rejects_duplicate_pak_contents() {
    let temp = tempfile::tempdir().unwrap();
    let source = temp.path().join("duplicate.zip");
    let file = File::create(&source).unwrap();
    let mut archive = ZipWriter::new(file);
    archive
        .start_file("first.pak", SimpleFileOptions::default())
        .unwrap();
    archive.write_all(b"same payload").unwrap();
    archive
        .start_file("nested/second.pak", SimpleFileOptions::default())
        .unwrap();
    archive.write_all(b"same payload").unwrap();
    archive.finish().unwrap();

    assert!(inspect_source(&source, &|_, _| {}).is_err());
}

#[test]
fn wrapper_rejects_unsupported_games_before_creating_output() {
    let temp = tempfile::tempdir().unwrap();
    let source = temp.path().join("download.pak");
    fs::write(&source, b"pak").unwrap();
    let digest = hash_file(&source).unwrap();
    assert!(
        wrap(
            &source,
            &digest,
            3,
            "https://mods.example/test.pak",
            "kh1-final-mix",
            temp.path(),
            &|_, _| {},
        )
        .is_err()
    );
    assert_eq!(fs::read_dir(temp.path()).unwrap().count(), 1);
}
