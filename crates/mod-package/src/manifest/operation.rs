//! The changes that a package can make.

use moogle_domain::{AssetTarget, Digest, ModId, PatchAction, VirtualPath};
use serde::Deserialize;

use super::content::{Content, contents_of};
use super::recipe::{ArchiveContentSpec, ArchiveRecipeSpec};
use super::tables::ListPatchKindSpec;
use super::target::TargetSpec;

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
        /// Whether a missing target should skip only this operation.
        #[serde(default)]
        if_target_exists: bool,
    },
    /// Replace an asset with another original logical game asset.
    CopyOriginal {
        /// Game asset to replace.
        target: TargetSpec,
        /// Original logical game asset to copy.
        source: TargetSpec,
        /// Whether a missing target should skip only this operation.
        #[serde(default)]
        if_target_exists: bool,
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
        /// Whether a missing target should skip only this operation.
        #[serde(default)]
        if_target_exists: bool,
    },
    /// Remove an asset when the selected adapter supports it.
    Remove {
        /// Game asset to remove.
        target: TargetSpec,
        /// Whether a missing target should skip only this operation.
        #[serde(default)]
        if_target_exists: bool,
    },
    /// Patch an existing root list table using a verified declarative source.
    ListPatch {
        /// Game list asset to patch.
        target: TargetSpec,
        /// Independently implemented table layout.
        table: ListPatchKindSpec,
        /// Package-relative patch under `content/`.
        source: VirtualPath,
        /// Expected uncompressed patch size.
        size: u64,
        /// Expected SHA-256 patch digest.
        sha256: Digest,
        /// Whether a missing target should skip only this operation.
        #[serde(default)]
        if_target_exists: bool,
    },
    /// Apply ordered declarative patches to one root list table.
    ListPatchSet {
        /// Game list asset to patch.
        target: TargetSpec,
        /// Independently implemented table layout.
        table: ListPatchKindSpec,
        /// Verified sources in low-to-high precedence order.
        sources: Vec<ArchiveContentSpec>,
        /// Whether a missing target should skip only this operation.
        #[serde(default)]
        if_target_exists: bool,
    },
    /// Rebuild an existing archive using a bounded native recipe.
    Transform {
        /// Game asset containing the outer archive.
        target: TargetSpec,
        /// Recursive recipe interpreted by the selected adapter.
        recipe: ArchiveRecipeSpec,
        /// Whether a missing target should skip only this operation.
        #[serde(default)]
        if_target_exists: bool,
    },
}

impl OperationSpec {
    /// Converts the manifest target into the game-independent domain target.
    #[must_use]
    pub fn target(&self) -> AssetTarget {
        match self {
            Self::Replace { target, .. }
            | Self::CopyOriginal { target, .. }
            | Self::Add { target, .. }
            | Self::Remove { target, .. }
            | Self::ListPatch { target, .. }
            | Self::ListPatchSet { target, .. }
            | Self::Transform { target, .. } => target.to_domain(),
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
            } => PatchAction::Replace(Content(source, *size, *sha256).of(package)),
            Self::CopyOriginal { source, .. } => PatchAction::CopyOriginal(source.to_domain()),
            Self::Add {
                source,
                size,
                sha256,
                ..
            } => PatchAction::Add(Content(source, *size, *sha256).of(package)),
            Self::Remove { .. } => PatchAction::Remove,
            Self::ListPatch { table, .. } | Self::ListPatchSet { table, .. } => {
                PatchAction::ListPatch {
                    kind: (*table).into(),
                    patches: contents_of(&self.content(), package),
                }
            }
            Self::Transform { recipe, .. } => PatchAction::Transform(recipe.to_domain(package)),
        }
    }

    /// Returns whether an absent installation target skips this operation.
    #[must_use]
    pub const fn target_is_optional(&self) -> bool {
        match self {
            Self::Replace {
                if_target_exists, ..
            }
            | Self::CopyOriginal {
                if_target_exists, ..
            }
            | Self::Add {
                if_target_exists, ..
            }
            | Self::Remove {
                if_target_exists, ..
            }
            | Self::ListPatch {
                if_target_exists, ..
            }
            | Self::ListPatchSet {
                if_target_exists, ..
            }
            | Self::Transform {
                if_target_exists, ..
            } => *if_target_exists,
        }
    }

    /// The files of the package that the operation uses.
    pub(crate) fn content(&self) -> Vec<Content<'_>> {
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
            }
            | Self::ListPatch {
                source,
                size,
                sha256,
                ..
            } => vec![Content(source, *size, *sha256)],
            Self::ListPatchSet { sources, .. } => {
                sources.iter().map(ArchiveContentSpec::content).collect()
            }
            Self::Remove { .. } | Self::CopyOriginal { .. } => Vec::new(),
            Self::Transform { recipe, .. } => recipe.content(),
        }
    }
}
