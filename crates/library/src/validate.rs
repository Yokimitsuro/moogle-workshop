//! Checks that a library makes sense.

use moogle_domain::{EditionId, GameId};
use std::collections::BTreeSet;
use std::path::Path;

use crate::error::LibraryError;
use crate::limits::{
    MAX_AUTHORS, MAX_DISPLAY_TEXT_BYTES, MAX_MODS_PER_PROFILE, MAX_PATH_BYTES,
    MAX_RELATIONS_PER_PACKAGE, MAX_VARIANTS_PER_PACKAGE,
};
use crate::package::{PackageDependency, PackageKey, PackageRecord, PackageVariant};
use crate::profile::{ModProfile, ProfileMod};

pub(crate) fn validate_package(package: &PackageRecord) -> Result<(), LibraryError> {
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
        let mut options = BTreeSet::new();
        for option in &variant.options {
            validate_variant_id(&option.id)?;
            validate_text("package option name", &option.name)?;
            if option.operation_count == 0 {
                return Err(LibraryError::InvalidVariantId(option.id.clone()));
            }
            if !options.insert(&option.id) {
                return Err(duplicate("package option", option.id.clone()));
            }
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

pub(crate) fn validate_selection(
    profile: &ModProfile,
    selection: &ProfileMod,
    package: &PackageRecord,
) -> Result<(), LibraryError> {
    let variant = find_variant(package, &selection.variant_id)?;
    validate_variant_edition(variant, &profile.edition)?;
    validate_variant_game(variant, profile.game.as_ref())?;
    for option in &selection.enabled_options {
        if !variant
            .options
            .iter()
            .any(|candidate| &candidate.id == option)
        {
            return Err(LibraryError::UnknownOption {
                variant: variant.id.clone(),
                option: option.clone(),
            });
        }
    }
    Ok(())
}

pub(crate) fn validate_variant_game(
    variant: &PackageVariant,
    game: Option<&GameId>,
) -> Result<(), LibraryError> {
    if let Some(game) = game
        && !variant.games.contains(game)
    {
        return Err(LibraryError::IncompatibleGame {
            variant: variant.id.clone(),
            game: game.clone(),
        });
    }
    Ok(())
}

pub(crate) fn find_variant<'a>(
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

pub(crate) fn validate_variant_edition(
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

pub(crate) fn validate_installation(folder: Option<&Path>) -> Result<(), LibraryError> {
    match folder {
        Some(folder)
            if !folder.is_absolute() || folder.to_string_lossy().len() > MAX_PATH_BYTES =>
        {
            Err(LibraryError::InvalidInstallation(folder.to_path_buf()))
        }
        _ => Ok(()),
    }
}

/// They are written in the list of the game, one for each line.
pub(crate) fn validate_folder_mods<'a>(
    folders: impl ExactSizeIterator<Item = &'a String>,
) -> Result<(), LibraryError> {
    check_count("folder mods", folders.len(), MAX_MODS_PER_PROFILE)?;
    for folder in folders {
        let is_name = !folder.trim().is_empty() && !folder.contains(['/', '\\']);
        if !is_name || folder.len() > MAX_PATH_BYTES || folder.contains(char::is_control) {
            return Err(LibraryError::InvalidDisplayText {
                field: "folder mod",
            });
        }
    }
    Ok(())
}

pub(crate) fn validate_text(field: &'static str, text: &str) -> Result<(), LibraryError> {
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

pub(crate) fn check_count(
    field: &'static str,
    count: usize,
    maximum: usize,
) -> Result<(), LibraryError> {
    if count > maximum {
        return Err(LibraryError::TooManyEntries { field, maximum });
    }
    Ok(())
}

pub(crate) fn duplicate(kind: &'static str, value: String) -> LibraryError {
    LibraryError::Duplicate { kind, value }
}

pub(crate) fn package_key_text(key: &PackageKey) -> String {
    format!("{}@{}", key.mod_id, key.version)
}
