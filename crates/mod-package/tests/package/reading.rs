//! Packages that are damaged, unsafe or too large.

use moogle_domain::Digest;
use moogle_mod_package::{ModPackage, PackageError, PackageLimits};
use tempfile::TempDir;

use crate::fixture::{CONTENT, digest, first_content, manifest, write_package};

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
fn verification_reports_completed_content_only_after_integrity_check() {
    let directory = TempDir::new().unwrap();
    let path = write_package(
        &directory,
        &manifest(digest(CONTENT), CONTENT.len()),
        &[("content/example.bin", CONTENT)],
    );
    let package = ModPackage::open(path, &PackageLimits::default()).unwrap();
    let events = std::cell::RefCell::new(Vec::new());
    package
        .verify_all_with_progress(&|completed, total| events.borrow_mut().push((completed, total)))
        .unwrap();
    assert_eq!(*events.borrow(), vec![(0, 1), (1, 1)]);

    let path = write_package(
        &directory,
        &manifest(digest(b"wrong digest"), CONTENT.len()),
        &[("content/example.bin", CONTENT)],
    );
    let package = ModPackage::open(path, &PackageLimits::default()).unwrap();
    events.borrow_mut().clear();
    assert!(
        package
            .verify_all_with_progress(&|completed, total| events
                .borrow_mut()
                .push((completed, total)))
            .is_err()
    );
    assert_eq!(*events.borrow(), vec![(0, 1)]);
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

#[test]
fn an_almost_empty_file_is_not_mistaken_for_a_bomb() {
    // Zeros compress about as well as Deflate allows, close to 1032:1.
    let empty = vec![0_u8; 8 * 1024 * 1024];
    let directory = TempDir::new().expect("create temp directory");
    let path = write_package(
        &directory,
        &manifest(digest(&empty), empty.len()),
        &[("content/example.bin", &empty)],
    );
    assert!(std::fs::metadata(&path).unwrap().len() < empty.len() as u64 / 500);
    ModPackage::open(&path, &PackageLimits::default())
        .unwrap()
        .verify_all()
        .unwrap();

    let limits = PackageLimits {
        max_compression_ratio: 500,
        ..PackageLimits::default()
    };
    assert!(matches!(
        ModPackage::open(&path, &limits),
        Err(PackageError::CompressionRatioExceeded { .. })
    ));
}

#[test]
fn default_limits_accept_large_normalized_operation_inventories() {
    let directory = TempDir::new().unwrap();
    let expected_digest = digest(CONTENT);
    let mut text = r#"format_version = 1
id = "example.large-inventory"
name = "Large inventory fixture"
version = "1.0.0"
authors = ["Moogle Workshop tests"]

[[variants]]
id = "kh2-pc"
games = ["kh2"]
editions = ["pc"]
stores = ["steam", "epic"]
"#
    .to_owned();
    for index in 0..5_000 {
        text.push_str(&format!(
            r#"
[[variants.operations]]
kind = "replace"
target = {{ path = "obj/large-inventory-{index:05}.bin" }}
source = "content/example.bin"
size = {}
sha256 = "{}"
"#,
            CONTENT.len(),
            expected_digest
        ));
    }
    assert!(text.len() > 1024 * 1024);

    let path = write_package(&directory, &text, &[("content/example.bin", CONTENT)]);
    let package = ModPackage::open(&path, &PackageLimits::default()).unwrap();
    assert_eq!(package.manifest().variants[0].operations.len(), 5_000);

    let one_mib_limit = PackageLimits {
        max_manifest_bytes: 1024 * 1024,
        ..PackageLimits::default()
    };
    assert!(matches!(
        ModPackage::open(path, &one_mib_limit),
        Err(PackageError::ManifestTooLarge { .. })
    ));
}
