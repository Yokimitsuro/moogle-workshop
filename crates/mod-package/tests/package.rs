use moogle_domain::{ContentRef, Digest, PatchAction};
use moogle_mod_package::{MANIFEST_NAME, ModManifest, ModPackage, PackageError, PackageLimits};
use sha2::{Digest as ShaDigest, Sha256};
use std::fs::File;
use std::io::Write;
use std::path::PathBuf;
use tempfile::TempDir;
use zip::CompressionMethod;
use zip::write::SimpleFileOptions;

const CONTENT: &[u8] = b"synthetic replacement";

fn digest(bytes: &[u8]) -> Digest {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    Digest::new(hasher.finalize().into())
}

fn manifest(expected_digest: Digest, size: usize) -> String {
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

fn write_package(directory: &TempDir, manifest_text: &str, entries: &[(&str, &[u8])]) -> PathBuf {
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

fn first_content(manifest: &ModManifest) -> ContentRef {
    match manifest.variants[0].operations[0].action(&manifest.id) {
        PatchAction::Replace(content) => content,
        _ => panic!("fixture should contain a replacement"),
    }
}

#[test]
fn opens_and_verifies_a_synthetic_package_without_extraction() {
    let directory = TempDir::new().expect("create temp directory");
    let expected_digest = digest(CONTENT);
    let path = write_package(
        &directory,
        &manifest(expected_digest, CONTENT.len()),
        &[("content/example.bin", CONTENT)],
    );

    let package =
        ModPackage::open(&path, &PackageLimits::default()).expect("package should be valid");
    package.verify_all().expect("digest should match");
    assert_eq!(package.manifest().id.as_str(), "example.synthetic");

    let mut copied = Vec::new();
    package
        .copy_content_to(&first_content(package.manifest()), &mut copied)
        .expect("stream copy should succeed");
    assert_eq!(copied, CONTENT);
    assert!(!directory.path().join("content").exists());
}

#[test]
fn rejects_content_digest_mismatch_during_streaming_verification() {
    let directory = TempDir::new().expect("create temp directory");
    let path = write_package(
        &directory,
        &manifest(Digest::new([0; 32]), CONTENT.len()),
        &[("content/example.bin", CONTENT)],
    );
    let package =
        ModPackage::open(&path, &PackageLimits::default()).expect("structure should be valid");

    assert!(matches!(
        package.verify_all(),
        Err(PackageError::ContentDigestMismatch { .. })
    ));
}

#[test]
fn rejects_unsafe_or_ambiguous_archive_paths() {
    let directory = TempDir::new().expect("create temp directory");
    let path = write_package(
        &directory,
        &manifest(digest(CONTENT), CONTENT.len()),
        &[("content\\example.bin", CONTENT)],
    );

    assert!(matches!(
        ModPackage::open(&path, &PackageLimits::default()),
        Err(PackageError::AmbiguousSeparator(_))
    ));
}

#[test]
fn rejects_hidden_unreferenced_content() {
    let directory = TempDir::new().expect("create temp directory");
    let path = write_package(
        &directory,
        &manifest(digest(CONTENT), CONTENT.len()),
        &[("content/hidden.bin", CONTENT)],
    );

    assert!(matches!(
        ModPackage::open(&path, &PackageLimits::default()),
        Err(PackageError::UndeclaredContent(_))
    ));
}

#[test]
fn rejects_case_colliding_entries() {
    let directory = TempDir::new().expect("create temp directory");
    let text = manifest(digest(CONTENT), CONTENT.len());
    let path = write_package(
        &directory,
        &text,
        &[
            ("content/example.bin", CONTENT),
            ("CONTENT/EXAMPLE.BIN", CONTENT),
        ],
    );

    assert!(matches!(
        ModPackage::open(&path, &PackageLimits::default()),
        Err(PackageError::DuplicateEntry(_))
    ));
}

#[test]
fn manifest_rejects_unknown_fields() {
    let directory = TempDir::new().expect("create temp directory");
    let mut text = manifest(digest(CONTENT), CONTENT.len());
    text.push_str("unknown = true\n");
    let path = write_package(&directory, &text, &[("content/example.bin", CONTENT)]);

    assert!(matches!(
        ModPackage::open(&path, &PackageLimits::default()),
        Err(PackageError::ManifestToml(_))
    ));
}

#[test]
fn enforces_configured_entry_limits_before_streaming() {
    let directory = TempDir::new().expect("create temp directory");
    let path = write_package(
        &directory,
        &manifest(digest(CONTENT), CONTENT.len()),
        &[("content/example.bin", CONTENT)],
    );
    let limits = PackageLimits {
        max_entries: 1,
        ..PackageLimits::default()
    };

    assert!(matches!(
        ModPackage::open(&path, &limits),
        Err(PackageError::TooManyEntries { .. })
    ));
}
