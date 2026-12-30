//! What each mod asks for.

use moogle_domain::{AssetTarget, ModId, PatchAction};

/// Operations requested by one enabled mod.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModIntent {
    /// Stable mod identifier.
    pub mod_id: ModId,
    /// Precedence; lower priorities are applied first.
    pub priority: i32,
    /// Operations in author-declared order.
    pub operations: Vec<ModOperationIntent>,
}

/// A game-independent operation before its source mod is attached.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModOperationIntent {
    /// Target asset.
    pub target: AssetTarget,
    /// Declarative action.
    pub action: PatchAction,
    /// Skip this operation only when the selected installation has no such target.
    pub target_is_optional: bool,
}

/// The first one is applied first, so the last one wins.
pub(crate) fn sort_by_precedence(mods: &mut [ModIntent]) {
    mods.sort_by(|left, right| {
        left.priority
            .cmp(&right.priority)
            .then_with(|| left.mod_id.cmp(&right.mod_id))
    });
}
