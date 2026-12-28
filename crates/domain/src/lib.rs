//! Game-independent domain types for Moogle Workshop.

mod digest;
mod ids;
mod installation;
mod paths;
mod plan;
mod recipe;
#[cfg(test)]
mod tests;

pub use digest::{Digest, DigestParseError};
pub use ids::{
    AdapterId, AssetKey, AssetNamespace, AssetPartition, EditionId, GameId, IdError,
    InstallationId, ModId, PlanId, ProfileId, StoreId, TransactionId,
};
pub use installation::{DetectionEvidence, GameBuild, GameInstallation, HostPlatform};
pub use paths::{InstallPath, InstallPathError, VirtualPath, VirtualPathError};
pub use plan::{AssetTarget, ContentRef, PatchAction, PatchOperation, PatchPlan, PlanError};
pub use recipe::{
    ArchiveEntryAction, ArchiveEntryRecipe, ArchiveEntrySelector, ArchiveFormat, ArchiveRecipe,
    ListPatchKind, MessageLanguage, MessagePatchKind,
};
