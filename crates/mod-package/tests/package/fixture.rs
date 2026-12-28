//! Small packages in temporary folders.

use moogle_domain::{ContentRef, Digest, PatchAction};
use moogle_mod_package::{MANIFEST_NAME, ModManifest, ModPackage, PackageLimits};
use sha2::{Digest as _, Sha256};
use std::fs::File;
use std::io::Write;
use std::path::PathBuf;
use tempfile::TempDir;
use zip::CompressionMethod;
use zip::write::SimpleFileOptions;

pub(crate) const CONTENT: &[u8] = b"synthetic replacement";

pub(crate) fn digest(bytes: &[u8]) -> Digest {
    Digest::new(Sha256::digest(bytes).into())
}

pub(crate) fn manifest(expected_digest: Digest, size: usize) -> String {
    format!(
        r#"format_version = 1
id = "example.synthetic"
name = "Synthetic package"
version = "1.0.0"
authors = ["Moogle Workshop tests"]

[[variants]]
id = "kh2-pc"
games = ["kh2"]
editions = ["pc"]
stores = ["steam", "epic"]

[[variants.operations]]
kind = "replace"
target = {{ path = "obj/example.bin" }}
source = "content/example.bin"
size = {size}
sha256 = "{expected_digest}"
"#
    )
}

pub(crate) fn write_package(
    directory: &TempDir,
    manifest_text: &str,
    entries: &[(&str, &[u8])],
) -> PathBuf {
    let path = directory.path().join("test.khmod");
    let file = File::create(&path).expect("create synthetic package");
    let mut writer = zip::ZipWriter::new(file);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    writer
        .start_file(MANIFEST_NAME, options)
        .expect("write manifest entry");
    writer
        .write_all(manifest_text.as_bytes())
        .expect("write manifest");
    for (name, bytes) in entries {
        writer
            .start_file(*name, options)
            .expect("write synthetic entry");
        writer.write_all(bytes).expect("write synthetic content");
    }
    writer.finish().expect("finish synthetic package");
    path
}

pub(crate) fn first_content(manifest: &ModManifest) -> ContentRef {
    match manifest.variants[0].operations[0].action(&manifest.id) {
        PatchAction::Replace(content) => content,
        _ => panic!("fixture should contain a replacement"),
    }
}

/// Writes a package, opens it and checks all its files.
pub(crate) fn verified_package(
    directory: &TempDir,
    manifest: &str,
    entries: &[(&str, &[u8])],
) -> ModPackage {
    let path = write_package(directory, manifest, entries);
    let package = ModPackage::open(path, &PackageLimits::default()).unwrap();
    package.verify_all().unwrap();
    package
}

pub(crate) fn first_action(package: &ModPackage) -> PatchAction {
    package.manifest().variants[0].operations[0].action(&package.manifest().id)
}
