//! Reusable orchestration from a resolved local profile to a verified patch plan.

use moogle_domain::{InstallationId, ModId, ProfileId};
use moogle_library::{
    ModLibrary, PackageConflict, PackageDependency, PackageKey, PackageOption, PackageRecord,
    PackageVariant,
};
use moogle_mod_package::{ModManifest, ModPackage, PackageError, PackageLimits};
use moogle_planner::{ModIntent, ModOperationIntent, PatchPlanner, PlanOutcome, PlannerError};
use moogle_profile_resolver::{ProfileResolver, ResolutionReport, ResolverError};
use semver::Version;
use std::path::Path;
use thiserror::Error;

/// A resolved profile and, when it is not blocked, its verified declarative plan.
#[derive(Debug)]
pub struct ProfilePlan {
    /// Dependency and declared-conflict resolution used for the plan.
    pub resolution: ResolutionReport,
    /// Plan outcome; absent when resolution contains blocking issues.
    pub outcome: Option<PlanOutcome>,
    /// Packages whose payload digests were streamed and verified.
    pub verified_packages: usize,
}

/// Failure while reopening packages or composing a profile plan.
#[derive(Debug, Error)]
pub enum ProfilePlanningError {
    /// Profile resolution could not inspect library state.
    #[error(transparent)]
    Resolution(#[from] ResolverError),
    /// One selected package could not be reopened or failed streaming verification.
    #[error("package '{mod_id}' {version} could not be opened or verified: {source}")]
    PackageAccess {
        /// Stable package identity.
        mod_id: ModId,
        /// Selected package release.
        version: Version,
        /// Package reader failure.
        #[source]
        source: Box<PackageError>,
    },
    /// Reopened metadata no longer matches the library import record.
    #[error("package '{mod_id}' {version} changed since it was imported")]
    PackageMetadataChanged {
        /// Stable package identity.
        mod_id: ModId,
        /// Selected package release.
        version: Version,
    },
    /// A selected variant disappeared from its package.
    #[error("package '{mod_id}' {version} no longer contains variant '{variant_id}'")]
    MissingVariant {
        /// Stable package identity.
        mod_id: ModId,
        /// Selected package release.
        version: Version,
        /// Package-local variant requested by the profile.
        variant_id: String,
    },
    /// Game-independent plan composition failed.
    #[error(transparent)]
    Planner(#[from] PlannerError),
}

/// Converts one already opened package into the persistent metadata model.
#[must_use]
pub fn package_record(package: &ModPackage) -> PackageRecord {
    package_record_from_manifest(package.path(), package.manifest())
}

/// Resolves a profile, reopens and verifies every enabled package, then composes its plan.
///
/// Blocking dependency or declared-conflict issues return a successful result without a plan.
/// No game installation is read or written by this function.
pub fn prepare_profile_plan(
    library: &ModLibrary,
    profile_id: ProfileId,
    installation: InstallationId,
    limits: &PackageLimits,
) -> Result<ProfilePlan, ProfilePlanningError> {
    prepare_profile_plan_with_progress(library, profile_id, installation, limits, &mut |_, _| true)
}

/// Cancellable package verification; returning false stops before game writes.
pub fn prepare_profile_plan_with_progress(
    library: &ModLibrary,
    profile_id: ProfileId,
    installation: InstallationId,
    limits: &PackageLimits,
    progress: &mut dyn FnMut(u64, u64) -> bool,
) -> Result<ProfilePlan, ProfilePlanningError> {
    let resolution = ProfileResolver::resolve(library, profile_id)?;
    if !resolution.can_plan() {
        return Ok(ProfilePlan {
            resolution,
            outcome: None,
            verified_packages: 0,
        });
    }

    let mut intents = Vec::with_capacity(resolution.ordered.len());
    for selection in &resolution.ordered {
        let record = library
            .packages
            .iter()
            .find(|record| record.key == selection.package)
            .expect("resolved selections reference validated library packages");
        let package = ModPackage::open(&record.path, limits)
            .map_err(|source| package_access_error(&record.key, source))?;
        package
            .verify_all_cancellable(progress)
            .map_err(|source| package_access_error(&record.key, source))?;
        if package_record(&package) != *record {
            return Err(ProfilePlanningError::PackageMetadataChanged {
                mod_id: record.key.mod_id.clone(),
                version: record.key.version.clone(),
            });
        }
        let variant = package
            .manifest()
            .variants
            .iter()
            .find(|variant| variant.id == selection.variant_id)
            .ok_or_else(|| ProfilePlanningError::MissingVariant {
                mod_id: record.key.mod_id.clone(),
                version: record.key.version.clone(),
                variant_id: selection.variant_id.clone(),
            })?;
        let operations = variant
            .operations
            .iter()
            .chain(
                variant
                    .optional_groups
                    .iter()
                    .filter(|group| selection.enabled_options.contains(&group.id))
                    .flat_map(|group| group.operations.iter()),
            )
            .map(|operation| ModOperationIntent {
                target: operation.target(),
                action: operation.action(&record.key.mod_id),
                target_is_optional: operation.target_is_optional(),
            })
            .collect();
        intents.push(ModIntent {
            mod_id: record.key.mod_id.clone(),
            priority: selection.priority,
            operations,
        });
    }

    let verified_packages = intents.len();
    let outcome = PatchPlanner::plan(installation, intents)?;
    Ok(ProfilePlan {
        resolution,
        outcome: Some(outcome),
        verified_packages,
    })
}

fn package_access_error(key: &PackageKey, source: PackageError) -> ProfilePlanningError {
    ProfilePlanningError::PackageAccess {
        mod_id: key.mod_id.clone(),
        version: key.version.clone(),
        source: Box::new(source),
    }
}

fn package_record_from_manifest(path: &Path, manifest: &ModManifest) -> PackageRecord {
    PackageRecord {
        key: PackageKey {
            mod_id: manifest.id.clone(),
            version: manifest.version.clone(),
        },
        path: path.to_path_buf(),
        name: manifest.name.clone(),
        authors: manifest.authors.clone(),
        dependencies: manifest
            .dependencies
            .iter()
            .map(|dependency| PackageDependency {
                mod_id: dependency.id.clone(),
                requirement: dependency.requirement.clone(),
                optional: dependency.optional,
            })
            .collect(),
        conflicts: manifest
            .conflicts
            .iter()
            .map(|conflict| PackageConflict {
                mod_id: conflict.id.clone(),
                requirement: conflict.requirement.clone(),
            })
            .collect(),
        variants: manifest
            .variants
            .iter()
            .map(|variant| PackageVariant {
                id: variant.id.clone(),
                games: variant.games.clone(),
                editions: variant.editions.clone(),
                operation_count: variant.operations.len()
                    + variant
                        .optional_groups
                        .iter()
                        .map(|group| group.operations.len())
                        .sum::<usize>(),
                options: variant
                    .optional_groups
                    .iter()
                    .map(|group| PackageOption {
                        id: group.id.clone(),
                        name: group.name.clone(),
                        operation_count: group.operations.len(),
                    })
                    .collect(),
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use moogle_domain::{AssetTarget, Digest, EditionId, GameId};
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

    fn assign_enabled(
        library: &mut ModLibrary,
        profile: ProfileId,
        key: PackageKey,
        priority: i32,
    ) {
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

        assert_eq!(result.verified_packages, 2);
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
        assert_eq!(result.verified_packages, 0);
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
}
