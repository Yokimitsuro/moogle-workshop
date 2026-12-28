//! Where the changes go.

use moogle_domain::{AssetTarget, PatchAction};
use moogle_mod_package::{ManifestError, ModPackage, PackageError, PackageLimits};
use tempfile::TempDir;

use crate::fixture::{CONTENT, digest, first_action, manifest, verified_package, write_package};

#[test]
fn version_four_copies_original_assets_without_package_content() {
    let directory = TempDir::new().unwrap();
    let manifest = r#"format_version = 4
id = "example.original-copy"
name = "Original copy fixture"
version = "1.0.0"
authors = ["Moogle Workshop tests"]

[[variants]]
id = "kh2-pc"
games = ["kh2"]
editions = ["pc"]
stores = ["steam", "epic"]

[[variants.operations]]
kind = "copy_original"
target = { path = "obj/destination.bin" }
source = { path = "obj/original.bin" }
"#;
    let package = verified_package(&directory, manifest, &[]);
    assert!(matches!(
        first_action(&package),
        PatchAction::CopyOriginal(AssetTarget::Path(path))
            if path.as_str() == "obj/original.bin"
    ));

    let old_manifest = manifest.replacen("format_version = 4", "format_version = 3", 1);
    let old_path = write_package(&directory, &old_manifest, &[]);
    assert!(matches!(
        ModPackage::open(old_path, &PackageLimits::default()),
        Err(PackageError::Manifest(
            ManifestError::OriginalCopyRequiresVersion4
        ))
    ));
}

#[test]
fn path_target_preserves_an_optional_storage_partition() {
    let directory = TempDir::new().unwrap();
    let text = manifest(digest(CONTENT), CONTENT.len())
        .replace("format_version = 1", "format_version = 2")
        .replace(
            "target = { path = \"obj/example.bin\" }",
            "target = { path = \"obj/example.bin\", partition = \"kh2_fifth\" }",
        );
    let path = write_package(&directory, &text, &[("content/example.bin", CONTENT)]);
    let package = ModPackage::open(path, &PackageLimits::default()).unwrap();
    assert!(matches!(
        package.manifest().variants[0].operations[0].target(),
        AssetTarget::PartitionedPath { partition, path }
            if partition.as_str() == "kh2_fifth" && path.as_str() == "obj/example.bin"
    ));
    package.verify_all().unwrap();
}

#[test]
fn path_target_rejects_an_unsafe_storage_partition() {
    let directory = TempDir::new().unwrap();
    let text = manifest(digest(CONTENT), CONTENT.len()).replace(
        "target = { path = \"obj/example.bin\" }",
        "target = { path = \"obj/example.bin\", partition = \"../kh2_fifth\" }",
    );
    let path = write_package(&directory, &text, &[("content/example.bin", CONTENT)]);
    assert!(ModPackage::open(path, &PackageLimits::default()).is_err());
}

#[test]
fn version_one_rejects_partitioned_path_targets() {
    let directory = TempDir::new().unwrap();
    let text = manifest(digest(CONTENT), CONTENT.len()).replace(
        "target = { path = \"obj/example.bin\" }",
        "target = { path = \"obj/example.bin\", partition = \"kh2_fifth\" }",
    );
    let path = write_package(&directory, &text, &[("content/example.bin", CONTENT)]);
    assert!(matches!(
        ModPackage::open(path, &PackageLimits::default()),
        Err(PackageError::Manifest(
            ManifestError::PartitionRequiresVersion2
        ))
    ));
}
