use super::*;
use moogle_domain::{AssetTarget, Digest, EditionId, GameId, InstallationId, ModId, ProfileId};
use moogle_library::{ModLibrary, PackageDependency, PackageKey, PackageRecord, PackageVariant};
use moogle_mod_package::{ModPackage, PackageLimits};
use semver::Version;
use sha2::{Digest as ShaDigest, Sha256};
use std::fs::File;
use std::io::Write;
use std::path::PathBuf;
use tempfile::TempDir;
use zip::CompressionMethod;
use zip::write::SimpleFileOptions;

const CONTENT: &[u8] = b"synthetic profile payload";

fn digest(bytes: &[u8]) -> Digest {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    Digest::new(hasher.finalize().into())
}

fn write_package(
    directory: &TempDir,
    id: &str,
    dependency: Option<&str>,
    target: &str,
    bytes: &[u8],
    declared_digest: Digest,
) -> PathBuf {
    let dependency = dependency.map_or_else(String::new, |dependency| {
        format!(
            "\n[[dependencies]]\nid = \"{dependency}\"\nrequirement = \"*\"\noptional = false\n"
        )
    });
    let manifest = format!(
        r#"format_version = 1
id = "{id}"
name = "{id}"
version = "1.0.0"
authors = ["Moogle Workshop tests"]
{dependency}
[[variants]]
id = "default"
games = ["kh.test"]
editions = ["pc.test"]

[[variants.operations]]
kind = "replace"
target = {{ path = "{target}" }}
source = "content/payload.bin"
size = {size}
sha256 = "{declared_digest}"
"#,
        size = bytes.len()
    );
    let path = directory.path().join(format!("{id}.khmod"));
    let file = File::create(&path).expect("create synthetic package");
    let mut writer = zip::ZipWriter::new(file);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    writer
        .start_file(moogle_mod_package::MANIFEST_NAME, options)
        .expect("write manifest entry");
    writer
        .write_all(manifest.as_bytes())
        .expect("write manifest");
    writer
        .start_file("content/payload.bin", options)
        .expect("write content entry");
    writer.write_all(bytes).expect("write content");
    writer.finish().expect("finish package");
    path
}

fn write_optional_package(directory: &TempDir) -> PathBuf {
    let manifest = format!(
        r#"format_version = 3
id = "options.mod"
name = "Options"
version = "1.0.0"
authors = ["Moogle Workshop tests"]

[[variants]]
id = "default"
games = ["kh.test"]
editions = ["pc.test"]

[[variants.operations]]
kind = "replace"
target = {{ path = "base.bin" }}
source = "content/base.bin"
size = {size}
sha256 = "{digest}"

[[variants.optional_groups]]
id = "extra"
name = "Extra component"

[[variants.optional_groups.operations]]
kind = "replace"
target = {{ path = "extra.bin" }}
source = "content/extra.bin"
size = {size}
sha256 = "{digest}"
"#,
        size = CONTENT.len(),
        digest = digest(CONTENT),
    );
    let path = directory.path().join("options.khmod");
    let file = File::create(&path).unwrap();
    let mut writer = zip::ZipWriter::new(file);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    writer
        .start_file(moogle_mod_package::MANIFEST_NAME, options)
        .unwrap();
    writer.write_all(manifest.as_bytes()).unwrap();
    for name in ["content/base.bin", "content/extra.bin"] {
        writer.start_file(name, options).unwrap();
        writer.write_all(CONTENT).unwrap();
    }
    writer.finish().unwrap();
    path
}

fn import_package(library: &mut ModLibrary, path: PathBuf) -> PackageKey {
    let package = ModPackage::open(path, &PackageLimits::default()).expect("open package");
    let record = package_record(&package);
    let key = record.key.clone();
    library.import_package(record).expect("import metadata");
    key
}

fn profile(library: &mut ModLibrary) -> ProfileId {
    library
        .create_profile(
            "Planning",
            EditionId::new("pc.test").expect("valid edition"),
        )
        .expect("create profile")
}

fn assign_enabled(library: &mut ModLibrary, profile: ProfileId, key: PackageKey, priority: i32) {
    let mod_id = key.mod_id.clone();
    library
        .assign_mod(profile, key, "default", priority)
        .expect("assign package");
    library
        .set_mod_enabled(profile, &mod_id, true)
        .expect("enable package");
}

#[test]
fn dependency_order_becomes_effective_plan_precedence() {
    let directory = TempDir::new().expect("temp directory");
    let expected = digest(CONTENT);
    let feature = write_package(
        &directory,
        "feature.mod",
        Some("core.mod"),
        "feature.bin",
        CONTENT,
        expected,
    );
    let core = write_package(&directory, "core.mod", None, "core.bin", CONTENT, expected);
    let mut library = ModLibrary::default();
    let feature_key = import_package(&mut library, feature);
    let core_key = import_package(&mut library, core);
    let profile = profile(&mut library);
    assign_enabled(&mut library, profile, feature_key, 0);
    assign_enabled(&mut library, profile, core_key, 10);

    let result = prepare_profile_plan(
        &library,
        profile,
        InstallationId::new(),
        &PackageLimits::default(),
    )
    .expect("prepare plan");
    let outcome = result.outcome.expect("unblocked plan");

    assert_eq!(result.packages.len(), 2);
    assert_eq!(outcome.plan.operations()[0].source_mod.as_str(), "core.mod");
    assert_eq!(
        outcome.plan.operations()[1].source_mod.as_str(),
        "feature.mod"
    );
}

#[test]
fn planning_includes_only_optional_groups_enabled_by_the_profile() {
    let directory = TempDir::new().unwrap();
    let mut library = ModLibrary::default();
    let key = import_package(&mut library, write_optional_package(&directory));
    let mod_id = key.mod_id.clone();
    let profile = profile(&mut library);
    assign_enabled(&mut library, profile, key, 0);

    let initial = prepare_profile_plan(
        &library,
        profile,
        InstallationId::new(),
        &PackageLimits::default(),
    )
    .unwrap()
    .outcome
    .unwrap();
    assert_eq!(initial.plan.operations().len(), 1);
    assert!(matches!(
        &initial.plan.operations()[0].target,
        AssetTarget::Path(path) if path.as_str() == "base.bin"
    ));

    library
        .set_mod_option_enabled(profile, &mod_id, "extra", true)
        .unwrap();
    let enabled = prepare_profile_plan(
        &library,
        profile,
        InstallationId::new(),
        &PackageLimits::default(),
    )
    .unwrap()
    .outcome
    .unwrap();
    assert_eq!(enabled.plan.operations().len(), 2);
    assert!(enabled.plan.operations().iter().any(|operation| matches!(
        &operation.target,
        AssetTarget::Path(path) if path.as_str() == "extra.bin"
    )));
}

#[test]
fn top_profile_mod_is_last_in_the_patch_plan() {
    let directory = TempDir::new().unwrap();
    let expected = digest(CONTENT);
    let top = write_package(&directory, "top.mod", None, "same.bin", CONTENT, expected);
    let bottom = write_package(
        &directory,
        "bottom.mod",
        None,
        "same.bin",
        CONTENT,
        expected,
    );
    let mut library = ModLibrary::default();
    let top_key = import_package(&mut library, top);
    let bottom_key = import_package(&mut library, bottom);
    let profile = profile(&mut library);
    assign_enabled(&mut library, profile, top_key, 0);
    assign_enabled(&mut library, profile, bottom_key, 1);
    let result = prepare_profile_plan(
        &library,
        profile,
        InstallationId::new(),
        &PackageLimits::default(),
    )
    .unwrap();
    let outcome = result.outcome.unwrap();
    assert_eq!(
        outcome.plan.operations()[0].source_mod.as_str(),
        "bottom.mod"
    );
    assert_eq!(outcome.plan.operations()[1].source_mod.as_str(), "top.mod");
    assert_eq!(outcome.conflicts.len(), 1); // Priority does not hide overlap warnings.
}

#[test]
fn blocked_resolution_does_not_open_package_files() {
    let mut library = ModLibrary::default();
    let mod_id = ModId::new("blocked.mod").expect("valid id");
    let missing = ModId::new("missing.mod").expect("valid id");
    let record = PackageRecord {
        key: PackageKey {
            mod_id: mod_id.clone(),
            version: Version::new(1, 0, 0),
        },
        path: if cfg!(windows) {
            PathBuf::from(r"C:\missing\blocked.khmod")
        } else {
            PathBuf::from("/missing/blocked.khmod")
        },
        name: "Blocked".to_owned(),
        authors: vec!["Moogle Workshop tests".to_owned()],
        dependencies: vec![PackageDependency {
            mod_id: missing,
            requirement: semver::VersionReq::STAR,
            optional: false,
            url: None,
        }],
        conflicts: Vec::new(),
        variants: vec![PackageVariant {
            id: "default".to_owned(),
            games: vec![GameId::new("kh.test").expect("valid game")],
            editions: vec![EditionId::new("pc.test").expect("valid edition")],
            operation_count: 1,
            options: Vec::new(),
        }],
    };
    let key = record.key.clone();
    library.import_package(record).expect("import metadata");
    let profile = profile(&mut library);
    assign_enabled(&mut library, profile, key, 0);

    let result = prepare_profile_plan(
        &library,
        profile,
        InstallationId::new(),
        &PackageLimits::default(),
    )
    .expect("blocked resolution is a report");

    assert!(result.outcome.is_none());
    assert_eq!(result.packages.len(), 0);
    assert_eq!(result.resolution.issues.len(), 1);
}

#[test]
fn payload_digest_is_verified_before_a_plan_is_returned() {
    let directory = TempDir::new().expect("temp directory");
    let path = write_package(
        &directory,
        "tampered.mod",
        None,
        "asset.bin",
        CONTENT,
        Digest::new([0; 32]),
    );
    let mut library = ModLibrary::default();
    let key = import_package(&mut library, path);
    let profile = profile(&mut library);
    assign_enabled(&mut library, profile, key, 0);

    let result = prepare_profile_plan(
        &library,
        profile,
        InstallationId::new(),
        &PackageLimits::default(),
    );

    assert!(matches!(
        result,
        Err(ProfilePlanningError::PackageAccess { .. })
    ));
}

#[test]
fn changed_metadata_is_rejected_after_streaming_verification() {
    let directory = TempDir::new().expect("temp directory");
    let expected = digest(CONTENT);
    let path = write_package(
        &directory,
        "changed.mod",
        None,
        "asset.bin",
        CONTENT,
        expected,
    );
    let mut library = ModLibrary::default();
    let key = import_package(&mut library, path.clone());
    library.packages[0].name = "Stale imported name".to_owned();
    let profile = profile(&mut library);
    assign_enabled(&mut library, profile, key, 0);

    let result = prepare_profile_plan(
        &library,
        profile,
        InstallationId::new(),
        &PackageLimits::default(),
    );

    assert!(matches!(
        result,
        Err(ProfilePlanningError::PackageMetadataChanged { .. })
    ));
}

#[test]
fn clashes_follow_the_order_and_the_enabled_mods() {
    let directory = TempDir::new().unwrap();
    let mut library = ModLibrary::default();
    let profile = profile(&mut library);
    for (name, target, bytes, priority) in [
        ("first.mod", "Same.bin", CONTENT, 0),
        ("second.mod", "same.bin", b"another payload".as_slice(), 1),
        ("third.mod", "other.bin", CONTENT, 2),
    ] {
        let path = write_package(&directory, name, None, target, bytes, digest(bytes));
        let key = import_package(&mut library, path);
        assign_enabled(&mut library, profile, key, priority);
    }
    let clashes = |library: &ModLibrary| {
        profile_clashes(library, profile, &PackageLimits::default()).unwrap()
    };

    let found = clashes(&library);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].loser.as_str(), "second.mod");
    assert_eq!(found[0].winner.as_str(), "first.mod");
    assert_eq!((found[0].files, found[0].total), (1, 1));

    let second = ModId::new("second.mod").unwrap();
    library.set_mod_enabled(profile, &second, false).unwrap();
    assert!(clashes(&library).is_empty());
}
