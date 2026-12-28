//! What will be done to the files of a game.

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::digest::Digest;
use crate::ids::{AssetKey, AssetNamespace, AssetPartition, InstallationId, ModId, PlanId};
use crate::paths::VirtualPath;
use crate::recipe::{ArchiveEntryAction, ArchiveRecipe, ListPatchKind};

/// A game asset identified either by path or by an adapter-owned opaque key.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum AssetTarget {
    /// A named asset in a virtual game filesystem.
    Path(VirtualPath),
    /// A named asset constrained to one adapter-owned storage partition.
    PartitionedPath {
        /// Exact storage partition interpreted by the owning adapter.
        partition: AssetPartition,
        /// Virtual path inside that partition.
        path: VirtualPath,
    },
    /// A hashed or otherwise opaque asset identifier.
    Opaque {
        /// Meaning of the opaque key.
        namespace: AssetNamespace,
        /// Key interpreted by the owning adapter.
        key: AssetKey,
    },
}

/// Immutable content contained in a mod package.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContentRef {
    /// Package that owns the content.
    pub package: ModId,
    /// Safe path inside the package.
    pub path: VirtualPath,
    /// Uncompressed content size.
    pub size: u64,
    /// Expected SHA-256 digest.
    pub digest: Digest,
}

/// Declarative operation against one target asset.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PatchAction {
    /// Replace an existing asset with immutable content.
    Replace(ContentRef),
    /// Replace an asset with another verified original game asset.
    CopyOriginal(AssetTarget),
    /// Add content when the adapter supports extending the container.
    Add(ContentRef),
    /// Remove an asset when the adapter explicitly supports removal.
    Remove,
    /// Apply one or more ordered declarative patches to a root list table.
    ListPatch {
        /// Binary table layout and patch schema.
        kind: ListPatchKind,
        /// Verified patches in low-to-high precedence order.
        patches: Vec<ContentRef>,
    },
    /// Rebuild an existing archive using a bounded native recipe tree.
    Transform(ArchiveRecipe),
}

impl PatchAction {
    /// Returns every immutable package payload referenced by this action.
    #[must_use]
    pub fn content_refs(&self) -> Vec<&ContentRef> {
        fn recipe_refs<'a>(recipe: &'a ArchiveRecipe, output: &mut Vec<&'a ContentRef>) {
            for entry in &recipe.entries {
                match &entry.action {
                    ArchiveEntryAction::Replace(content) => output.push(content),
                    ArchiveEntryAction::CopyOriginal(_) => {}
                    ArchiveEntryAction::ListPatch { patches, .. } => {
                        output.extend(patches);
                    }
                    ArchiveEntryAction::MessagePatch { patches, .. } => {
                        output.extend(patches);
                    }
                    ArchiveEntryAction::SpawnPoint { source } => output.push(source),
                    ArchiveEntryAction::AreaDataScript { sources } => {
                        output.extend(sources);
                    }
                    ArchiveEntryAction::Transform(recipe) => recipe_refs(recipe, output),
                }
            }
        }

        match self {
            Self::Replace(content) | Self::Add(content) => vec![content],
            Self::Remove | Self::CopyOriginal(_) => Vec::new(),
            Self::ListPatch { patches, .. } => patches.iter().collect(),
            Self::Transform(recipe) => {
                let mut output = Vec::new();
                recipe_refs(recipe, &mut output);
                output
            }
        }
    }
}

/// One ordered operation in a patch plan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PatchOperation {
    /// Mod that requested the operation.
    pub source_mod: ModId,
    /// Asset affected by the operation.
    pub target: AssetTarget,
    /// Requested declarative action.
    pub action: PatchAction,
}

/// Immutable, deterministic operations prepared for one installation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PatchPlan {
    /// Unique plan identity.
    id: PlanId,
    /// Installation this plan was computed against.
    installation: InstallationId,
    /// Ordered operations, from lowest to highest precedence.
    operations: Vec<PatchOperation>,
    /// Operation indexes that may be skipped only when their target is absent.
    #[serde(default)]
    optional_target_operations: Vec<usize>,
    /// Conservative staging-space requirement.
    required_staging_bytes: u64,
}

/// Failure while constructing a patch plan.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum PlanError {
    /// Content sizes exceeded the supported range.
    #[error("patch plan staging size overflowed u64")]
    StagingSizeOverflow,
    /// An optional-target marker did not identify an operation in the plan.
    #[error("optional target operation index {0} is outside the patch plan")]
    InvalidOptionalTargetIndex(usize),
}

impl PatchPlan {
    /// Creates a plan and calculates its conservative content size.
    pub fn new(
        installation: InstallationId,
        operations: Vec<PatchOperation>,
    ) -> Result<Self, PlanError> {
        Self::new_with_optional_targets(installation, operations, Vec::new())
    }

    /// Creates a plan while retaining operations whose legacy targets are conditional.
    pub fn new_with_optional_targets(
        installation: InstallationId,
        operations: Vec<PatchOperation>,
        mut optional_target_operations: Vec<usize>,
    ) -> Result<Self, PlanError> {
        if let Some(index) = optional_target_operations
            .iter()
            .copied()
            .find(|index| *index >= operations.len())
        {
            return Err(PlanError::InvalidOptionalTargetIndex(index));
        }
        optional_target_operations.sort_unstable();
        optional_target_operations.dedup();
        let required_staging_bytes = operations.iter().try_fold(0_u64, |total, operation| {
            let size = match &operation.action {
                PatchAction::Replace(content) | PatchAction::Add(content) => content.size,
                PatchAction::Remove | PatchAction::CopyOriginal(_) => 0,
                PatchAction::ListPatch { patches, .. } => {
                    patches.iter().try_fold(0_u64, |total, patch| {
                        total
                            .checked_add(patch.size)
                            .ok_or(PlanError::StagingSizeOverflow)
                    })?
                }
                PatchAction::Transform(recipe) => recipe.required_staging_bytes()?,
            };
            total
                .checked_add(size)
                .ok_or(PlanError::StagingSizeOverflow)
        })?;

        Ok(Self {
            id: PlanId::new(),
            installation,
            operations,
            optional_target_operations,
            required_staging_bytes,
        })
    }

    /// Returns the immutable plan identity.
    #[must_use]
    pub const fn id(&self) -> PlanId {
        self.id
    }

    /// Returns the installation this plan targets.
    #[must_use]
    pub const fn installation(&self) -> InstallationId {
        self.installation
    }

    /// Returns operations in deterministic precedence order.
    #[must_use]
    pub fn operations(&self) -> &[PatchOperation] {
        &self.operations
    }

    /// Returns whether an operation may be skipped when, and only when, its target is absent.
    #[must_use]
    pub fn target_is_optional(&self, operation_index: usize) -> bool {
        self.optional_target_operations
            .binary_search(&operation_index)
            .is_ok()
    }

    /// Returns the conservative staging-space requirement.
    #[must_use]
    pub const fn required_staging_bytes(&self) -> u64 {
        self.required_staging_bytes
    }
}
