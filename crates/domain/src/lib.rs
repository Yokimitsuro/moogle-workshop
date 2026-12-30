//! Game-independent domain types for Moogle Workshop.

mod command;
mod digest;
mod ids;
mod installation;
mod paths;
mod plan;
mod recipe;
#[cfg(test)]
mod tests;

pub use command::{Flatpak, GameCommand};
pub use digest::{Digest, DigestParseError};
pub use ids::{
    AssetKey, AssetNamespace, AssetPartition, EditionId, GameId, IdError, InstallationId, ModId,
    PlanId, ProfileId, StoreId, TransactionId,
};
pub use installation::{DetectionEvidence, HostPlatform};
pub use paths::{InstallPath, InstallPathError, VirtualPath, VirtualPathError, is_portable_name};
pub use plan::{AssetTarget, ContentRef, PatchAction, PatchOperation, PatchPlan, PlanError};
pub use recipe::{
    ArchiveEntryAction, ArchiveEntryRecipe, ArchiveEntrySelector, ArchiveFormat, ArchiveRecipe,
    ListPatchKind, MessageLanguage, MessagePatchKind,
};
