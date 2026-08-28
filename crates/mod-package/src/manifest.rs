use crate::{FORMAT_VERSION, ManifestError, PackageLimits};
use khmm_domain::{
    AssetKey, AssetNamespace, AssetTarget, ContentRef, Digest, EditionId, GameId, ModId,
    PatchAction, StoreId, VirtualPath,
};
use semver::{Version, VersionReq};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

/// Top-level package manifest.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModManifest {
    /// Manifest schema version.
    pub format_version: u32,
    /// Stable package identity.
    pub id: ModId,
    /// User-facing title.
    pub name: String,
    /// Semantic package version.
    pub version: Version,
    /// Display names of package authors.
    pub authors: Vec<String>,
    /// Optional package description.
    #[serde(default)]
    pub description: Option<String>,
    /// Optional SPDX license expression or user-facing license identifier.
    #[serde(default)]
    pub license: Option<String>,
    /// Other packages required by this package.
    #[serde(default)]
    pub dependencies: Vec<DependencySpec>,
    /// Packages known to be incompatible.
    #[serde(default)]
    pub conflicts: Vec<ConflictSpec>,
    /// Game-specific alternatives contained in this package.
    pub variants: Vec<VariantManifest>,
}

/// Semantic dependency on another mod.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DependencySpec {
    /// Required mod identity.
    pub id: ModId,
    /// Accepted versions.
    pub requirement: VersionReq,
    /// Whether users may explicitly opt out.
    #[serde(default)]
    pub optional: bool,
}

/// Declared incompatibility with another mod.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConflictSpec {
    /// Conflicting mod identity.
    pub id: ModId,
    /// Conflicting versions. Defaults to all versions.
    #[serde(default = "any_version")]
    pub requirement: VersionReq,
}

fn any_version() -> VersionReq {
    VersionReq::STAR
}

/// One game, edition, store, and build alternative.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VariantManifest {
    /// Stable identifier local to the package.
    pub id: String,
    /// Games this variant may target.
    pub games: Vec<GameId>,
    /// Compatible editions; empty means adapter-determined.
    #[serde(default)]
    pub editions: Vec<EditionId>,
    /// Compatible stores or emulator distributions; empty means adapter-determined.
    #[serde(default)]
    pub stores: Vec<StoreId>,
    /// Exact adapter-defined build fingerprints; empty means adapter validation decides.
    #[serde(default)]
    pub builds: Vec<String>,
    /// Ordered declarative operations.
    pub operations: Vec<OperationSpec>,
}

/// Declarative operation encoded in a manifest.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum OperationSpec {
    /// Replace an existing asset.
    Replace {
        /// Game asset to replace.
        target: TargetSpec,
        /// Package-relative source under `content/`.
        source: VirtualPath,
        /// Expected uncompressed size.
        size: u64,
        /// Expected SHA-256 digest.
        sha256: Digest,
    },
    /// Add an asset to a container that explicitly supports extension.
    Add {
        /// Game asset to add.
        target: TargetSpec,
        /// Package-relative source under `content/`.
        source: VirtualPath,
        /// Expected uncompressed size.
        size: u64,
        /// Expected SHA-256 digest.
        sha256: Digest,
    },
    /// Remove an asset when the selected adapter supports it.
    Remove {
        /// Game asset to remove.
        target: TargetSpec,
    },
}

impl OperationSpec {
    /// Converts the manifest target into the game-independent domain target.
    #[must_use]
    pub fn target(&self) -> AssetTarget {
        match self {
            Self::Replace { target, .. } | Self::Add { target, .. } | Self::Remove { target } => {
                target.to_domain()
            }
        }
    }

    /// Converts the manifest action into the game-independent domain action.
    #[must_use]
    pub fn action(&self, package: &ModId) -> PatchAction {
        match self {
            Self::Replace {
                source,
                size,
                sha256,
                ..
            } => PatchAction::Replace(ContentRef {
                package: package.clone(),
                path: source.clone(),
                size: *size,
                digest: *sha256,
            }),
            Self::Add {
                source,
                size,
                sha256,
                ..
            } => PatchAction::Add(ContentRef {
                package: package.clone(),
                path: source.clone(),
                size: *size,
                digest: *sha256,
            }),
            Self::Remove { .. } => PatchAction::Remove,
        }
    }

    pub(crate) fn content(&self) -> Option<(&VirtualPath, u64, Digest)> {
        match self {
            Self::Replace {
                source,
                size,
                sha256,
                ..
            }
            | Self::Add {
                source,
                size,
                sha256,
                ..
            } => Some((source, *size, *sha256)),
            Self::Remove { .. } => None,
        }
    }
}

/// A target encoded either as a virtual path or an adapter-owned opaque key.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(untagged)]
pub enum TargetSpec {
    /// Named virtual game path.
    Path(PathTarget),
    /// Hashed or otherwise opaque adapter key.
    Opaque(OpaqueTarget),
}

impl TargetSpec {
    fn to_domain(&self) -> AssetTarget {
        match self {
            Self::Path(target) => AssetTarget::Path(target.path.clone()),
            Self::Opaque(target) => AssetTarget::Opaque {
                namespace: target.namespace.clone(),
                key: target.key.clone(),
            },
        }
    }
}

/// Path-based target fields.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PathTarget {
    /// Virtual path inside the game namespace.
    pub path: VirtualPath,
}

/// Opaque target fields.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpaqueTarget {
    /// Adapter-owned meaning of the key.
    pub namespace: AssetNamespace,
    /// Opaque value, such as a path hash.
    pub key: AssetKey,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ContentExpectation {
    pub(crate) size: u64,
    pub(crate) digest: Digest,
}

pub(crate) fn validate_manifest(
    manifest: &ModManifest,
    limits: &PackageLimits,
) -> Result<BTreeMap<VirtualPath, ContentExpectation>, ManifestError> {
    if manifest.format_version != FORMAT_VERSION {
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

    let mut dependency_ids = BTreeSet::new();
    for dependency in &manifest.dependencies {
        if dependency.id == manifest.id {
            return Err(ManifestError::SelfDependency);
        }
        if !dependency_ids.insert(dependency.id.clone()) {
            return Err(ManifestError::DuplicateDependency(dependency.id.clone()));
        }
    }
    let mut conflict_ids = BTreeSet::new();
    for conflict in &manifest.conflicts {
        if conflict.id == manifest.id {
            return Err(ManifestError::SelfConflict);
        }
        if !conflict_ids.insert(conflict.id.clone()) {
            return Err(ManifestError::DuplicateConflict(conflict.id.clone()));
        }
    }

    let mut variant_ids = BTreeSet::new();
    let mut content = BTreeMap::<VirtualPath, ContentExpectation>::new();
    for variant in &manifest.variants {
        validate_variant_id(&variant.id)?;
        if !variant_ids.insert(variant.id.clone()) {
            return Err(ManifestError::DuplicateVariant(variant.id.clone()));
        }
        if variant.games.is_empty() {
            return Err(ManifestError::VariantWithoutGame(variant.id.clone()));
        }
        if variant.operations.is_empty() {
            return Err(ManifestError::VariantWithoutOperations(variant.id.clone()));
        }

        let mut targets = BTreeSet::new();
        for operation in &variant.operations {
            let target = operation.target();
            if !targets.insert(target.clone()) {
                return Err(ManifestError::DuplicateTarget {
                    variant: variant.id.clone(),
                    target,
                });
            }
            if let Some((source, size, digest)) = operation.content() {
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
                if let Some(previous) = content.insert(source.clone(), expectation) {
                    if previous != expectation {
                        return Err(ManifestError::InconsistentContent(source.clone()));
                    }
                }
            }
        }
    }
    Ok(content)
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
