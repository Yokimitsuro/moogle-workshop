//! Checks a manifest before anything of the package is used.

use moogle_domain::{AssetTarget, VirtualPath};
use std::collections::{BTreeMap, BTreeSet};

use super::content::{Content, ContentExpectation};
use super::operation::OperationSpec;
use super::recipe::{
    ArchiveEntryActionSpec, ArchiveFormatSpec, ArchiveRecipeSpec, ArchiveSelectorSpec,
};
use super::schema::{ModManifest, VariantManifest};
use crate::{FORMAT_VERSION, MIN_FORMAT_VERSION, ManifestError, PackageLimits};

/// Checks the whole manifest and returns the files that the package must have.
pub(crate) fn validate_manifest(
    manifest: &ModManifest,
    limits: &PackageLimits,
) -> Result<BTreeMap<VirtualPath, ContentExpectation>, ManifestError> {
    if !(MIN_FORMAT_VERSION..=FORMAT_VERSION).contains(&manifest.format_version) {
        return Err(ManifestError::UnsupportedVersion(manifest.format_version));
    }
    validate_display_text("name", &manifest.name, 256)?;
    if manifest.authors.is_empty() {
        return Err(ManifestError::MissingAuthors);
    }
    for author in &manifest.authors {
        validate_display_text("author", author, 256)?;
    }
    if manifest.variants.is_empty() {
        return Err(ManifestError::MissingVariants);
    }
    validate_relations(manifest)?;
    let mut variants = BTreeSet::new();
    let mut content = BTreeMap::new();
    for variant in &manifest.variants {
        if !variants.insert(&variant.id) {
            return Err(ManifestError::DuplicateVariant(variant.id.clone()));
        }
        validate_variant(variant, manifest.format_version)?;
        for operation in operations(variant) {
            add_content(operation, limits, &mut content)?;
        }
    }
    Ok(content)
}

/// A mod cannot need itself, reject itself or name another mod twice.
fn validate_relations(manifest: &ModManifest) -> Result<(), ManifestError> {
    let mut dependencies = BTreeSet::new();
    for dependency in &manifest.dependencies {
        if dependency.id == manifest.id {
            return Err(ManifestError::SelfDependency);
        }
        if !dependencies.insert(&dependency.id) {
            return Err(ManifestError::DuplicateDependency(dependency.id.clone()));
        }
        if let Some(url) = &dependency.url {
            if manifest.format_version < 6 {
                return Err(ManifestError::DependencyUrlRequiresVersion6);
            }
            if !is_web_address(url) {
                return Err(ManifestError::InvalidDependencyUrl(dependency.id.clone()));
            }
        }
    }
    let mut conflicts = BTreeSet::new();
    for conflict in &manifest.conflicts {
        if conflict.id == manifest.id {
            return Err(ManifestError::SelfConflict);
        }
        if !conflicts.insert(&conflict.id) {
            return Err(ManifestError::DuplicateConflict(conflict.id.clone()));
        }
    }
    Ok(())
}

/// It is shown as a link.
fn is_web_address(url: &str) -> bool {
    url.starts_with("https://")
        && url.len() <= 2048
        && url.bytes().all(|byte| byte.is_ascii_graphic())
}

/// Every change of a variant, also the ones that the user must turn on.
fn operations(variant: &VariantManifest) -> impl Iterator<Item = &OperationSpec> {
    let optional = variant
        .optional_groups
        .iter()
        .flat_map(|group| &group.operations);
    variant.operations.iter().chain(optional)
}

fn validate_variant(variant: &VariantManifest, version: u32) -> Result<(), ManifestError> {
    validate_variant_id(&variant.id)?;
    if variant.games.is_empty() {
        return Err(ManifestError::VariantWithoutGame(variant.id.clone()));
    }
    if variant.operations.is_empty() && variant.optional_groups.is_empty() {
        return Err(ManifestError::VariantWithoutOperations(variant.id.clone()));
    }
    let mut groups = BTreeSet::new();
    for group in &variant.optional_groups {
        if version < 3 {
            return Err(ManifestError::OptionalGroupsRequireVersion3);
        }
        validate_variant_id(&group.id)
            .map_err(|_| ManifestError::InvalidOptionalGroupId(group.id.clone()))?;
        validate_display_text("optional group name", &group.name, 256)?;
        if let Some(choice) = &group.only_one_of {
            if version < 6 {
                return Err(ManifestError::OnlyOneOfRequiresVersion6);
            }
            validate_display_text("only_one_of", choice, 256)?;
        }
        if !groups.insert(&group.id) {
            return Err(ManifestError::DuplicateOptionalGroup {
                variant: variant.id.clone(),
                group: group.id.clone(),
            });
        }
        if group.operations.is_empty() {
            return Err(ManifestError::EmptyOptionalGroup {
                variant: variant.id.clone(),
                group: group.id.clone(),
            });
        }
    }
    let mut targets = BTreeSet::new();
    let groups = variant.optional_groups.iter();
    let groups = groups.map(|group| &group.operations);
    for operations in std::iter::once(&variant.operations).chain(groups) {
        // Since version 5, an option can replace the files of the changes before it.
        if version >= 5 {
            targets.clear();
        }
        for operation in operations {
            validate_operation(operation, version)?;
            let target = operation.target();
            if !targets.insert(target.clone()) {
                return Err(ManifestError::DuplicateTarget {
                    variant: variant.id.clone(),
                    target,
                });
            }
        }
    }
    Ok(())
}

fn validate_operation(operation: &OperationSpec, version: u32) -> Result<(), ManifestError> {
    let recipe = match operation {
        OperationSpec::Transform { recipe, .. } => Some(recipe),
        _ => None,
    };
    let is_patch = matches!(
        operation,
        OperationSpec::ListPatch { .. } | OperationSpec::ListPatchSet { .. }
    );
    if version < 2 && (recipe.is_some() || is_patch) {
        return Err(ManifestError::RecipeRequiresVersion2);
    }
    if version < 4
        && (matches!(operation, OperationSpec::CopyOriginal { .. })
            || recipe.is_some_and(|recipe| recipe_uses(recipe, is_original_copy)))
    {
        return Err(ManifestError::OriginalCopyRequiresVersion4);
    }
    if version < 5 && recipe.is_some_and(|recipe| recipe_uses(recipe, has_several_patches)) {
        return Err(ManifestError::SeveralPatchesRequireVersion5);
    }
    if version < 2 && matches!(operation.target(), AssetTarget::PartitionedPath { .. }) {
        return Err(ManifestError::PartitionRequiresVersion2);
    }
    if let Some(recipe) = recipe {
        validate_recipe(recipe, 1, &mut 0)?;
    }
    if matches!(operation, OperationSpec::ListPatchSet { sources, .. } if sources.is_empty()) {
        return Err(ManifestError::EmptyListPatchSet);
    }
    Ok(())
}

/// Adds the files of an operation. The same file must always have the same size and
/// digest.
fn add_content(
    operation: &OperationSpec,
    limits: &PackageLimits,
    files: &mut BTreeMap<VirtualPath, ContentExpectation>,
) -> Result<(), ManifestError> {
    for Content(source, size, digest) in operation.content() {
        if !source.as_str().starts_with("content/") {
            return Err(ManifestError::ContentOutsideRoot(source.clone()));
        }
        if size > limits.max_entry_bytes {
            return Err(ManifestError::ContentTooLarge {
                path: source.clone(),
                actual: size,
                maximum: limits.max_entry_bytes,
            });
        }
        let expectation = ContentExpectation { size, digest };
        if files
            .insert(source.clone(), expectation)
            .is_some_and(|previous| previous != expectation)
        {
            return Err(ManifestError::InconsistentContent(source.clone()));
        }
    }
    Ok(())
}

fn validate_recipe(
    recipe: &ArchiveRecipeSpec,
    depth: usize,
    entry_count: &mut usize,
) -> Result<(), ManifestError> {
    const MAX_RECIPE_DEPTH: usize = 16;
    const MAX_RECIPE_ENTRIES: usize = 65_536;
    if depth > MAX_RECIPE_DEPTH {
        return Err(ManifestError::RecipeTooDeep);
    }
    if recipe.entries.is_empty() {
        return Err(ManifestError::EmptyRecipe);
    }
    let mut selectors = BTreeSet::new();
    for entry in &recipe.entries {
        *entry_count = entry_count
            .checked_add(1)
            .ok_or(ManifestError::RecipeTooLarge)?;
        if *entry_count > MAX_RECIPE_ENTRIES {
            return Err(ManifestError::RecipeTooLarge);
        }
        if !selectors.insert(entry.selector.clone()) {
            return Err(ManifestError::DuplicateRecipeSelector);
        }
        if let ArchiveSelectorSpec::Named { name, .. } = &entry.selector
            && (name.is_empty()
                || name.len() > 4
                || !name.bytes().all(|byte| byte.is_ascii_graphic()))
        {
            return Err(ManifestError::InvalidRecipeName(name.clone()));
        }
        if recipe.format == ArchiveFormatSpec::Imgz
            && (!matches!(&entry.selector, ArchiveSelectorSpec::Position { .. })
                || !matches!(&entry.action, ArchiveEntryActionSpec::Replace { .. }))
        {
            return Err(ManifestError::InvalidImgzRecipe);
        }
        if matches!(
            recipe.format,
            ArchiveFormatSpec::BarV1 | ArchiveFormatSpec::BarV1Player | ArchiveFormatSpec::BarV1Raw
        ) && matches!(&entry.selector, ArchiveSelectorSpec::Name { .. })
        {
            return Err(ManifestError::InvalidBarRecipe);
        }
        if recipe.format == ArchiveFormatSpec::BbsArc {
            let valid_selector = matches!(
                &entry.selector,
                ArchiveSelectorSpec::Name { name }
                    if moogle_formats_bbs_arc::valid_name(name)
            );
            let valid_action = match &entry.action {
                ArchiveEntryActionSpec::Replace { .. }
                | ArchiveEntryActionSpec::CopyOriginal { .. } => true,
                ArchiveEntryActionSpec::Transform { recipe } => {
                    recipe.format == ArchiveFormatSpec::BbsArc
                }
                _ => false,
            };
            if !valid_selector || !valid_action {
                return Err(ManifestError::InvalidBbsArcRecipe);
            }
        }
        if let ArchiveEntryActionSpec::Transform { recipe } = &entry.action {
            validate_recipe(recipe, depth + 1, entry_count)?;
        }
        if let ArchiveEntryActionSpec::AreaDataScript { sources } = &entry.action
            && sources.is_empty()
        {
            return Err(ManifestError::EmptyAreaDataScript);
        }
        if let ArchiveEntryActionSpec::SynthesisPatch { sources, .. } = &entry.action
            && sources.is_empty()
        {
            return Err(ManifestError::EmptySynthesisPatch);
        }
    }
    Ok(())
}

fn recipe_uses(recipe: &ArchiveRecipeSpec, is_match: fn(&ArchiveEntryActionSpec) -> bool) -> bool {
    recipe.entries.iter().any(|entry| match &entry.action {
        ArchiveEntryActionSpec::Transform { recipe } => recipe_uses(recipe, is_match),
        action => is_match(action),
    })
}

fn is_original_copy(action: &ArchiveEntryActionSpec) -> bool {
    matches!(action, ArchiveEntryActionSpec::CopyOriginal { .. })
}

fn has_several_patches(action: &ArchiveEntryActionSpec) -> bool {
    matches!(
        action,
        ArchiveEntryActionSpec::ListPatch { then, .. }
            | ArchiveEntryActionSpec::MessagePatch { then, .. }
            if !then.is_empty()
    )
}

fn validate_display_text(
    field: &'static str,
    value: &str,
    maximum: usize,
) -> Result<(), ManifestError> {
    if value.trim().is_empty() {
        return Err(ManifestError::EmptyText(field));
    }
    if value.len() > maximum {
        return Err(ManifestError::TextTooLong { field, maximum });
    }
    Ok(())
}

fn validate_variant_id(value: &str) -> Result<(), ManifestError> {
    if value.is_empty()
        || value.len() > 128
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
    {
        return Err(ManifestError::InvalidVariantId(value.to_owned()));
    }
    Ok(())
}
