//! Validated, serializable local mod library and profile model.

use moogle_domain::{EditionId, GameId, ModId, ProfileId};
use semver::{Version, VersionReq};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use thiserror::Error;

/// Current on-disk library schema.
pub const LIBRARY_SCHEMA_VERSION: u32 = 1;
const MAX_PACKAGES: usize = 4_096;
const MAX_PROFILES: usize = 256;
const MAX_MODS_PER_PROFILE: usize = 4_096;
const MAX_VARIANTS_PER_PACKAGE: usize = 1_024;
const MAX_RELATIONS_PER_PACKAGE: usize = 1_024;
const MAX_AUTHORS: usize = 64;
const MAX_DISPLAY_TEXT_BYTES: usize = 256;
const MAX_PATH_BYTES: usize = 4_096;

/// Semantic identity of one immutable package release.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PackageKey {
    /// Stable mod identity.
    pub mod_id: ModId,
    /// Semantic package version.
    pub version: Version,
}

/// A package dependency retained for profile resolution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PackageDependency {
    /// Required mod identity.
    pub mod_id: ModId,
    /// Accepted semantic versions.
    pub requirement: VersionReq,
    /// Whether the user may explicitly opt out.
    pub optional: bool,
}

/// A declared package incompatibility.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PackageConflict {
    /// Incompatible mod identity.
    pub mod_id: ModId,
    /// Incompatible semantic versions.
    pub requirement: VersionReq,
}

/// Searchable metadata for one validated package variant.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PackageVariant {
    /// Identifier local to the package.
    pub id: String,
    /// Games declared by the package.
    pub games: Vec<GameId>,
    /// Compatible editions; empty delegates the decision to the adapter.
    pub editions: Vec<EditionId>,
    /// Number of declarative operations in the variant.
    pub operation_count: usize,
}

/// Metadata for one locally available `.khmod` file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PackageRecord {
    /// Immutable package identity.
    pub key: PackageKey,
    /// Absolute location of the package file.
    pub path: PathBuf,
    /// User-facing mod name.
    pub name: String,
    /// User-facing author names.
    pub authors: Vec<String>,
    /// Dependencies declared by this release.
    pub dependencies: Vec<PackageDependency>,
    /// Conflicts declared by this release.
    pub conflicts: Vec<PackageConflict>,
    /// Validated alternatives contained in this package.
    pub variants: Vec<PackageVariant>,
}

/// One mod selection inside a profile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProfileMod {
    /// Selected package release.
    pub package: PackageKey,
    /// Selected package-local variant.
    pub variant_id: String,
    /// Whether the selection participates in planning.
    pub enabled: bool,
    /// Precedence from lowest to highest; ties are deterministic.
    pub priority: i32,
}

/// Direction used to change one mod's precedence inside a profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoveDirection {
    /// Move one slot earlier in the profile's precedence order.
    Earlier,
    /// Move one slot later in the profile's precedence order.
    Later,
}

/// A named set of mod choices for one game edition.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModProfile {
    /// Stable local identity.
    pub id: ProfileId,
    /// User-facing profile name.
    pub name: String,
    /// Edition targeted by this profile.
    pub edition: EditionId,
    /// Selected mods in user-managed order.
    pub mods: Vec<ProfileMod>,
}

/// Complete serializable state of the local library.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModLibrary {
    /// Schema used to serialize this state.
    pub schema_version: u32,
    /// Locally imported package releases.
    pub packages: Vec<PackageRecord>,
    /// User-created profiles.
    pub profiles: Vec<ModProfile>,
    /// Profile currently selected in the UI.
    pub active_profile: Option<ProfileId>,
}

impl Default for ModLibrary {
    fn default() -> Self {
        Self {
            schema_version: LIBRARY_SCHEMA_VERSION,
            packages: Vec::new(),
            profiles: Vec::new(),
            active_profile: None,
        }
    }
}

/// Failure while validating or changing local library state.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum LibraryError {
    /// State was written by an unsupported schema.
    #[error("unsupported library schema version {0}")]
    UnsupportedSchema(u32),
    /// A bounded collection exceeded its resource limit.
    #[error("{field} exceeds its maximum of {maximum} entries")]
    TooManyEntries {
        /// Collection being validated.
        field: &'static str,
        /// Maximum supported entries.
        maximum: usize,
    },
    /// User-facing text was empty or too long.
    #[error("{field} must contain between 1 and {MAX_DISPLAY_TEXT_BYTES} bytes")]
    InvalidDisplayText {
        /// Field being validated.
        field: &'static str,
    },
    /// Package path was relative, too long, or not a `.khmod` file.
    #[error("package path must be an absolute .khmod file path: {0}")]
    InvalidPackagePath(PathBuf),
    /// Package contained no authors.
    #[error("package must contain at least one author")]
    MissingAuthors,
    /// Package contained no usable variants.
    #[error("package must contain at least one variant")]
    MissingVariants,
    /// Package-local variant identifier was malformed.
    #[error("invalid package variant identifier '{0}'")]
    InvalidVariantId(String),
    /// A repeated package, profile, variant, or relationship was found.
    #[error("duplicate {kind} '{value}'")]
    Duplicate {
        /// Kind of repeated value.
        kind: &'static str,
        /// Display form of the repeated value.
        value: String,
    },
    /// Referenced package is not present in the library.
    #[error("package '{0}@{1}' is not present in the library")]
    UnknownPackage(ModId, Version),
    /// Referenced profile does not exist.
    #[error("profile '{0}' does not exist")]
    UnknownProfile(ProfileId),
    /// Referenced variant does not exist in the selected package.
    #[error("variant '{variant}' does not exist in package '{package}@{version}'")]
    UnknownVariant {
        /// Package identity.
        package: ModId,
        /// Package version.
        version: Version,
        /// Variant identity.
        variant: String,
    },
    /// The selected variant explicitly excludes the profile edition.
    #[error("variant '{variant}' does not support edition '{edition}'")]
    IncompatibleVariant {
        /// Variant identity.
        variant: String,
        /// Profile edition.
        edition: EditionId,
    },
    /// A release of the same mod is already assigned to the profile.
    #[error("mod '{0}' is already assigned to the profile")]
    ModAlreadyAssigned(ModId),
    /// A profile does not contain the requested mod.
    #[error("mod '{0}' is not assigned to the profile")]
    ModNotAssigned(ModId),
    /// A package cannot be removed while a profile references it.
    #[error("package '{0}@{1}' is still used by a profile")]
    PackageInUse(ModId, Version),
    /// A package declared a dependency or conflict against itself.
    #[error("package '{mod_id}' cannot declare itself as a {kind}")]
    SelfRelation {
        /// Relationship kind.
        kind: &'static str,
        /// Package identity.
        mod_id: ModId,
    },
}

impl ModLibrary {
    /// Validates state after deserialization or before persistence.
    pub fn validate(&self) -> Result<(), LibraryError> {
        if self.schema_version != LIBRARY_SCHEMA_VERSION {
            return Err(LibraryError::UnsupportedSchema(self.schema_version));
        }
        check_count("packages", self.packages.len(), MAX_PACKAGES)?;
        check_count("profiles", self.profiles.len(), MAX_PROFILES)?;

        let mut package_keys = BTreeSet::new();
        for package in &self.packages {
            validate_package(package)?;
            if !package_keys.insert(package.key.clone()) {
                return Err(duplicate("package", package_key_text(&package.key)));
            }
        }

        let mut profile_ids = BTreeSet::new();
        for profile in &self.profiles {
            validate_text("profile name", &profile.name)?;
            check_count("profile mods", profile.mods.len(), MAX_MODS_PER_PROFILE)?;
            if !profile_ids.insert(profile.id) {
                return Err(duplicate("profile", profile.id.to_string()));
            }

            let mut selected_mods = BTreeSet::new();
            for selection in &profile.mods {
                if !selected_mods.insert(selection.package.mod_id.clone()) {
                    return Err(LibraryError::ModAlreadyAssigned(
                        selection.package.mod_id.clone(),
                    ));
                }
                let package = self.package(&selection.package)?;
                validate_selection(profile, selection, package)?;
            }
        }

        if let Some(active_profile) = self.active_profile
            && !profile_ids.contains(&active_profile)
        {
            return Err(LibraryError::UnknownProfile(active_profile));
        }
        Ok(())
    }

    /// Inserts a validated package release, replacing metadata for the same key.
    pub fn import_package(&mut self, package: PackageRecord) -> Result<(), LibraryError> {
        validate_package(&package)?;
        let mut candidate = self.clone();
        if let Some(existing) = candidate
            .packages
            .iter_mut()
            .find(|existing| existing.key == package.key)
        {
            *existing = package;
        } else {
            check_count("packages", candidate.packages.len() + 1, MAX_PACKAGES)?;
            candidate.packages.push(package);
            candidate
                .packages
                .sort_by(|left, right| left.key.cmp(&right.key));
        }
        candidate.validate()?;
        *self = candidate;
        Ok(())
    }

    /// Removes one package release when no profile still references it.
    pub fn remove_package(&mut self, key: &PackageKey) -> Result<PackageRecord, LibraryError> {
        if self
            .profiles
            .iter()
            .flat_map(|profile| &profile.mods)
            .any(|selection| &selection.package == key)
        {
            return Err(LibraryError::PackageInUse(
                key.mod_id.clone(),
                key.version.clone(),
            ));
        }
        let index = self
            .packages
            .iter()
            .position(|package| &package.key == key)
            .ok_or_else(|| LibraryError::UnknownPackage(key.mod_id.clone(), key.version.clone()))?;
        Ok(self.packages.remove(index))
    }

    /// Creates and activates an empty profile.
    pub fn create_profile(
        &mut self,
        name: impl Into<String>,
        edition: EditionId,
    ) -> Result<ProfileId, LibraryError> {
        let name = name.into();
        validate_text("profile name", &name)?;
        check_count("profiles", self.profiles.len() + 1, MAX_PROFILES)?;
        let id = ProfileId::new();
        self.profiles.push(ModProfile {
            id,
            name,
            edition,
            mods: Vec::new(),
        });
        self.active_profile = Some(id);
        Ok(id)
    }

    /// Selects an existing profile for the UI.
    pub fn set_active_profile(&mut self, profile: ProfileId) -> Result<(), LibraryError> {
        self.profile(profile)?;
        self.active_profile = Some(profile);
        Ok(())
    }

    /// Adds one disabled-by-default package selection to a profile.
    pub fn assign_mod(
        &mut self,
        profile_id: ProfileId,
        package_key: PackageKey,
        variant_id: impl Into<String>,
        priority: i32,
    ) -> Result<(), LibraryError> {
        let variant_id = variant_id.into();
        let package = self.package(&package_key)?;
        let edition = self.profile(profile_id)?.edition.clone();
        let variant = find_variant(package, &variant_id)?;
        validate_variant_edition(variant, &edition)?;
        if self
            .profile(profile_id)?
            .mods
            .iter()
            .any(|selection| selection.package.mod_id == package_key.mod_id)
        {
            return Err(LibraryError::ModAlreadyAssigned(package_key.mod_id));
        }

        let profile = self.profile_mut(profile_id)?;
        check_count("profile mods", profile.mods.len() + 1, MAX_MODS_PER_PROFILE)?;
        profile.mods.push(ProfileMod {
            package: package_key,
            variant_id,
            enabled: false,
            priority,
        });
        sort_profile_mods(profile);
        Ok(())
    }

    /// Enables or disables one assigned mod.
    pub fn set_mod_enabled(
        &mut self,
        profile_id: ProfileId,
        mod_id: &ModId,
        enabled: bool,
    ) -> Result<(), LibraryError> {
        let selection = self.selection_mut(profile_id, mod_id)?;
        selection.enabled = enabled;
        Ok(())
    }

    /// Changes mod precedence and restores deterministic ordering.
    pub fn set_mod_priority(
        &mut self,
        profile_id: ProfileId,
        mod_id: &ModId,
        priority: i32,
    ) -> Result<(), LibraryError> {
        let profile = self.profile_mut(profile_id)?;
        let selection = profile
            .mods
            .iter_mut()
            .find(|selection| &selection.package.mod_id == mod_id)
            .ok_or_else(|| LibraryError::ModNotAssigned(mod_id.clone()))?;
        selection.priority = priority;
        sort_profile_mods(profile);
        Ok(())
    }

    /// Moves one assigned mod by one slot and normalizes all profile priorities.
    pub fn move_mod(
        &mut self,
        profile_id: ProfileId,
        mod_id: &ModId,
        direction: MoveDirection,
    ) -> Result<bool, LibraryError> {
        let profile = self.profile_mut(profile_id)?;
        sort_profile_mods(profile);
        let index = profile
            .mods
            .iter()
            .position(|selection| &selection.package.mod_id == mod_id)
            .ok_or_else(|| LibraryError::ModNotAssigned(mod_id.clone()))?;
        let target = match direction {
            MoveDirection::Earlier => index.checked_sub(1),
            MoveDirection::Later => (index + 1 < profile.mods.len()).then_some(index + 1),
        };
        let Some(target) = target else {
            return Ok(false);
        };
        profile.mods.swap(index, target);
        for (priority, selection) in profile.mods.iter_mut().enumerate() {
            selection.priority =
                i32::try_from(priority).expect("profile mod count is bounded below the i32 range");
        }
        Ok(true)
    }

    fn package(&self, key: &PackageKey) -> Result<&PackageRecord, LibraryError> {
        self.packages
            .iter()
            .find(|package| &package.key == key)
            .ok_or_else(|| LibraryError::UnknownPackage(key.mod_id.clone(), key.version.clone()))
    }

    fn profile(&self, id: ProfileId) -> Result<&ModProfile, LibraryError> {
        self.profiles
            .iter()
            .find(|profile| profile.id == id)
            .ok_or(LibraryError::UnknownProfile(id))
    }

    fn profile_mut(&mut self, id: ProfileId) -> Result<&mut ModProfile, LibraryError> {
        self.profiles
            .iter_mut()
            .find(|profile| profile.id == id)
            .ok_or(LibraryError::UnknownProfile(id))
    }

    fn selection_mut(
        &mut self,
        profile_id: ProfileId,
        mod_id: &ModId,
    ) -> Result<&mut ProfileMod, LibraryError> {
        self.profile_mut(profile_id)?
            .mods
            .iter_mut()
            .find(|selection| &selection.package.mod_id == mod_id)
            .ok_or_else(|| LibraryError::ModNotAssigned(mod_id.clone()))
    }
}

fn validate_package(package: &PackageRecord) -> Result<(), LibraryError> {
    validate_package_path(&package.path)?;
    validate_text("package name", &package.name)?;
    if package.authors.is_empty() {
        return Err(LibraryError::MissingAuthors);
    }
    check_count("authors", package.authors.len(), MAX_AUTHORS)?;
    for author in &package.authors {
        validate_text("author", author)?;
    }
    if package.variants.is_empty() {
        return Err(LibraryError::MissingVariants);
    }
    check_count(
        "package variants",
        package.variants.len(),
        MAX_VARIANTS_PER_PACKAGE,
    )?;
    check_count(
        "package dependencies",
        package.dependencies.len(),
        MAX_RELATIONS_PER_PACKAGE,
    )?;
    check_count(
        "package conflicts",
        package.conflicts.len(),
        MAX_RELATIONS_PER_PACKAGE,
    )?;

    let mut variants = BTreeSet::new();
    for variant in &package.variants {
        validate_variant_id(&variant.id)?;
        if variant.games.is_empty() || variant.operation_count == 0 {
            return Err(LibraryError::InvalidVariantId(variant.id.clone()));
        }
        if !variants.insert(&variant.id) {
            return Err(duplicate("variant", variant.id.clone()));
        }
    }
    validate_unique_relations(package, "dependency", &package.dependencies)?;
    let mut conflicts = BTreeSet::new();
    for conflict in &package.conflicts {
        if conflict.mod_id == package.key.mod_id {
            return Err(LibraryError::SelfRelation {
                kind: "conflict",
                mod_id: package.key.mod_id.clone(),
            });
        }
        if !conflicts.insert(&conflict.mod_id) {
            return Err(duplicate("conflict", conflict.mod_id.to_string()));
        }
    }
    Ok(())
}

fn validate_unique_relations(
    package: &PackageRecord,
    kind: &'static str,
    dependencies: &[PackageDependency],
) -> Result<(), LibraryError> {
    let mut ids = BTreeSet::new();
    for dependency in dependencies {
        if dependency.mod_id == package.key.mod_id {
            return Err(LibraryError::SelfRelation {
                kind,
                mod_id: package.key.mod_id.clone(),
            });
        }
        if !ids.insert(&dependency.mod_id) {
            return Err(duplicate(kind, dependency.mod_id.to_string()));
        }
    }
    Ok(())
}

fn validate_selection(
    profile: &ModProfile,
    selection: &ProfileMod,
    package: &PackageRecord,
) -> Result<(), LibraryError> {
    let variant = find_variant(package, &selection.variant_id)?;
    validate_variant_edition(variant, &profile.edition)
}

fn find_variant<'a>(
    package: &'a PackageRecord,
    variant_id: &str,
) -> Result<&'a PackageVariant, LibraryError> {
    package
        .variants
        .iter()
        .find(|variant| variant.id == variant_id)
        .ok_or_else(|| LibraryError::UnknownVariant {
            package: package.key.mod_id.clone(),
            version: package.key.version.clone(),
            variant: variant_id.to_owned(),
        })
}

fn validate_variant_edition(
    variant: &PackageVariant,
    edition: &EditionId,
) -> Result<(), LibraryError> {
    if !variant.editions.is_empty() && !variant.editions.contains(edition) {
        return Err(LibraryError::IncompatibleVariant {
            variant: variant.id.clone(),
            edition: edition.clone(),
        });
    }
    Ok(())
}

fn validate_package_path(path: &Path) -> Result<(), LibraryError> {
    let text = path.to_string_lossy();
    let is_khmod = path
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("khmod"));
    if !path.is_absolute() || text.len() > MAX_PATH_BYTES || !is_khmod {
        return Err(LibraryError::InvalidPackagePath(path.to_path_buf()));
    }
    Ok(())
}

fn validate_text(field: &'static str, text: &str) -> Result<(), LibraryError> {
    if text.trim().is_empty() || text.len() > MAX_DISPLAY_TEXT_BYTES {
        return Err(LibraryError::InvalidDisplayText { field });
    }
    Ok(())
}

fn validate_variant_id(value: &str) -> Result<(), LibraryError> {
    if value.is_empty()
        || value.len() > 128
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
    {
        return Err(LibraryError::InvalidVariantId(value.to_owned()));
    }
    Ok(())
}

fn check_count(field: &'static str, count: usize, maximum: usize) -> Result<(), LibraryError> {
    if count > maximum {
        return Err(LibraryError::TooManyEntries { field, maximum });
    }
    Ok(())
}

fn duplicate(kind: &'static str, value: String) -> LibraryError {
    LibraryError::Duplicate { kind, value }
}

fn package_key_text(key: &PackageKey) -> String {
    format!("{}@{}", key.mod_id, key.version)
}

fn sort_profile_mods(profile: &mut ModProfile) {
    profile.mods.sort_by(|left, right| {
        left.priority
            .cmp(&right.priority)
            .then_with(|| left.package.cmp(&right.package))
            .then_with(|| left.variant_id.cmp(&right.variant_id))
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn package_path(name: &str) -> PathBuf {
        if cfg!(windows) {
            PathBuf::from(format!(r"C:\mods\{name}.khmod"))
        } else {
            PathBuf::from(format!("/mods/{name}.khmod"))
        }
    }

    fn edition(value: &str) -> EditionId {
        EditionId::new(value).expect("valid edition")
    }

    fn package(mod_id: &str, version: Version, supported_edition: &str) -> PackageRecord {
        PackageRecord {
            key: PackageKey {
                mod_id: ModId::new(mod_id).expect("valid mod id"),
                version,
            },
            path: package_path(mod_id),
            name: format!("Test {mod_id}"),
            authors: vec!["Tester".to_owned()],
            dependencies: Vec::new(),
            conflicts: Vec::new(),
            variants: vec![PackageVariant {
                id: "default".to_owned(),
                games: vec![GameId::new("kh.test").expect("valid game")],
                editions: vec![edition(supported_edition)],
                operation_count: 1,
            }],
        }
    }

    #[test]
    fn importing_the_same_release_updates_in_place() {
        let mut library = ModLibrary::default();
        let mut record = package("author.mod", Version::new(1, 0, 0), "kh.collection");
        library
            .import_package(record.clone())
            .expect("valid package");
        record.name = "Updated title".to_owned();
        library.import_package(record).expect("valid replacement");

        assert_eq!(library.packages.len(), 1);
        assert_eq!(library.packages[0].name, "Updated title");
        library.validate().expect("valid library");
    }

    #[test]
    fn profiles_activate_assign_and_order_mods_deterministically() {
        let target_edition = edition("kh.collection");
        let first = package("z.mod", Version::new(1, 0, 0), target_edition.as_str());
        let second = package("a.mod", Version::new(2, 0, 0), target_edition.as_str());
        let first_key = first.key.clone();
        let second_key = second.key.clone();
        let mut library = ModLibrary::default();
        library.import_package(first).expect("valid first package");
        library
            .import_package(second)
            .expect("valid second package");
        let profile = library
            .create_profile("Mi perfil", target_edition)
            .expect("valid profile");

        library
            .assign_mod(profile, first_key, "default", 20)
            .expect("assign first");
        library
            .assign_mod(profile, second_key, "default", 10)
            .expect("assign second");
        library
            .set_mod_enabled(profile, &ModId::new("a.mod").expect("valid id"), true)
            .expect("enable mod");

        assert_eq!(library.active_profile, Some(profile));
        assert_eq!(library.profiles[0].mods[0].package.mod_id.as_str(), "a.mod");
        assert!(library.profiles[0].mods[0].enabled);
        library.validate().expect("valid library");
    }

    #[test]
    fn priority_changes_restore_sorted_precedence() {
        let target_edition = edition("kh.collection");
        let first = package("first.mod", Version::new(1, 0, 0), target_edition.as_str());
        let second = package("second.mod", Version::new(1, 0, 0), target_edition.as_str());
        let first_key = first.key.clone();
        let second_key = second.key.clone();
        let mut library = ModLibrary::default();
        library.import_package(first).expect("valid first package");
        library
            .import_package(second)
            .expect("valid second package");
        let profile = library
            .create_profile("Orden", target_edition)
            .expect("valid profile");
        library
            .assign_mod(profile, first_key, "default", 0)
            .expect("assign first");
        library
            .assign_mod(profile, second_key, "default", 1)
            .expect("assign second");

        library
            .set_mod_priority(profile, &ModId::new("second.mod").expect("valid id"), -1)
            .expect("change priority");

        assert_eq!(
            library.profiles[0].mods[0].package.mod_id.as_str(),
            "second.mod"
        );
    }

    #[test]
    fn assignment_rejects_unknown_or_incompatible_variants() {
        let mut library = ModLibrary::default();
        let record = package("author.mod", Version::new(1, 0, 0), "kh.one");
        let key = record.key.clone();
        library.import_package(record).expect("valid package");
        let profile = library
            .create_profile("KH distinto", edition("kh.three"))
            .expect("valid profile");

        assert!(matches!(
            library.assign_mod(profile, key.clone(), "missing", 0),
            Err(LibraryError::UnknownVariant { .. })
        ));
        assert!(matches!(
            library.assign_mod(profile, key, "default", 0),
            Err(LibraryError::IncompatibleVariant { .. })
        ));
    }

    #[test]
    fn validation_rejects_relative_paths_and_dangling_active_profiles() {
        let mut invalid_package = package("author.mod", Version::new(1, 0, 0), "kh.one");
        invalid_package.path = PathBuf::from("relative.khmod");
        assert!(matches!(
            ModLibrary::default().import_package(invalid_package),
            Err(LibraryError::InvalidPackagePath(_))
        ));

        let library = ModLibrary {
            active_profile: Some(ProfileId::new()),
            ..ModLibrary::default()
        };
        assert!(matches!(
            library.validate(),
            Err(LibraryError::UnknownProfile(_))
        ));
    }

    #[test]
    fn reimport_is_atomic_when_a_selected_variant_would_disappear() {
        let target_edition = edition("kh.collection");
        let record = package("author.mod", Version::new(1, 0, 0), target_edition.as_str());
        let key = record.key.clone();
        let mut library = ModLibrary::default();
        library
            .import_package(record.clone())
            .expect("valid package");
        let profile = library
            .create_profile("Activo", target_edition)
            .expect("valid profile");
        library
            .assign_mod(profile, key, "default", 0)
            .expect("valid selection");

        let mut incompatible_update = record;
        incompatible_update.variants[0].id = "replacement".to_owned();
        assert!(matches!(
            library.import_package(incompatible_update),
            Err(LibraryError::UnknownVariant { .. })
        ));
        assert_eq!(library.packages[0].variants[0].id, "default");
        library.validate().expect("original state remains valid");
    }

    #[test]
    fn removing_a_package_is_blocked_while_a_profile_uses_it() {
        let target_edition = edition("kh.collection");
        let record = package("author.mod", Version::new(1, 0, 0), target_edition.as_str());
        let key = record.key.clone();
        let mut library = ModLibrary::default();
        library.import_package(record).expect("valid package");
        let profile = library
            .create_profile("Activo", target_edition)
            .expect("valid profile");
        library
            .assign_mod(profile, key.clone(), "default", 0)
            .expect("valid selection");

        assert!(matches!(
            library.remove_package(&key),
            Err(LibraryError::PackageInUse(_, _))
        ));
        assert_eq!(library.packages.len(), 1);
    }

    #[test]
    fn moving_mods_normalizes_priorities_and_stops_at_boundaries() {
        let target_edition = edition("kh.collection");
        let first = package("first.mod", Version::new(1, 0, 0), target_edition.as_str());
        let second = package("second.mod", Version::new(1, 0, 0), target_edition.as_str());
        let first_key = first.key.clone();
        let second_key = second.key.clone();
        let mut library = ModLibrary::default();
        library.import_package(first).expect("valid first package");
        library
            .import_package(second)
            .expect("valid second package");
        let profile = library
            .create_profile("Orden", target_edition)
            .expect("valid profile");
        library
            .assign_mod(profile, first_key, "default", -100)
            .expect("assign first");
        library
            .assign_mod(profile, second_key, "default", 100)
            .expect("assign second");

        assert!(
            library
                .move_mod(
                    profile,
                    &ModId::new("second.mod").expect("valid id"),
                    MoveDirection::Earlier,
                )
                .expect("move second")
        );
        assert_eq!(
            library.profiles[0]
                .mods
                .iter()
                .map(|selection| (selection.package.mod_id.as_str(), selection.priority))
                .collect::<Vec<_>>(),
            [("second.mod", 0), ("first.mod", 1)]
        );
        assert!(
            !library
                .move_mod(
                    profile,
                    &ModId::new("second.mod").expect("valid id"),
                    MoveDirection::Earlier,
                )
                .expect("boundary is a no-op")
        );
        assert!(
            library
                .move_mod(
                    profile,
                    &ModId::new("second.mod").expect("valid id"),
                    MoveDirection::Later,
                )
                .expect("move second back")
        );
        assert_eq!(
            library.profiles[0]
                .mods
                .iter()
                .map(|selection| (selection.package.mod_id.as_str(), selection.priority))
                .collect::<Vec<_>>(),
            [("first.mod", 0), ("second.mod", 1)]
        );
        assert!(
            !library
                .move_mod(
                    profile,
                    &ModId::new("second.mod").expect("valid id"),
                    MoveDirection::Later,
                )
                .expect("last boundary is a no-op")
        );
    }
}
