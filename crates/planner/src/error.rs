use moogle_domain::{ModId, PlanError};
use thiserror::Error;

/// Failure while validating or composing enabled mod intents.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum PlannerError {
    /// Enabled mods declared more operations than one bounded plan may contain.
    #[error("patch plan contains {actual} operations; maximum is {maximum}")]
    TooManyOperations {
        /// Number of declared operations, saturated on integer overflow.
        actual: usize,
        /// Maximum supported operation count.
        maximum: usize,
    },
    /// A content reference points at a package other than the declaring mod.
    #[error("mod '{mod_id}' references content owned by '{content_owner}'")]
    ContentOwnerMismatch {
        /// Mod that declared the operation.
        mod_id: ModId,
        /// Package recorded in the content reference.
        content_owner: ModId,
    },
    /// Domain plan construction failed.
    #[error(transparent)]
    InvalidPlan(#[from] PlanError),
}
