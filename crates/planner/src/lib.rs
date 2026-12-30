//! Deterministic, game-independent patch planning.

mod clashes;

use moogle_domain::{
    AssetTarget, InstallationId, ModId, PatchAction, PatchOperation, PatchPlan, PlanError,
};
use std::collections::BTreeMap;
use thiserror::Error;

pub use clashes::{Clash, find_clashes};

/// Hard limit applied before flattening operations into a plan.
pub const MAX_PLAN_OPERATIONS: usize = 100_000;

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

/// Multiple enabled mods targeting the same asset.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conflict {
    /// Contended target.
    pub target: AssetTarget,
    /// Mods participating in deterministic precedence order.
    pub mods: Vec<ModId>,
}

/// Patch plan plus conflicts that the UI must disclose before installation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanOutcome {
    /// Ordered, immutable plan.
    pub plan: PatchPlan,
    /// Detected cross-mod target conflicts.
    pub conflicts: Vec<Conflict>,
}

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

/// The first one is applied first, so the last one wins.
fn sort_by_precedence(mods: &mut [ModIntent]) {
    mods.sort_by(|left, right| {
        left.priority
            .cmp(&right.priority)
            .then_with(|| left.mod_id.cmp(&right.mod_id))
    });
}

/// Composes enabled mods without accessing or changing a game installation.
#[derive(Debug, Default)]
pub struct PatchPlanner;

impl PatchPlanner {
    /// Creates a deterministic plan. Lower priorities apply first; ties use mod ID order.
    pub fn plan(
        installation: InstallationId,
        mut mods: Vec<ModIntent>,
    ) -> Result<PlanOutcome, PlannerError> {
        let operation_count = mods.iter().fold(0_usize, |total, intent| {
            total.saturating_add(intent.operations.len())
        });
        if operation_count > MAX_PLAN_OPERATIONS {
            return Err(PlannerError::TooManyOperations {
                actual: operation_count,
                maximum: MAX_PLAN_OPERATIONS,
            });
        }
        sort_by_precedence(&mut mods);

        let mut operations = Vec::with_capacity(operation_count);
        let mut optional_target_operations = Vec::new();
        let mut target_mods: BTreeMap<AssetTarget, Vec<ModId>> = BTreeMap::new();

        for mod_intent in mods {
            for operation in mod_intent.operations {
                for content in operation.action.content_refs() {
                    if content.package != mod_intent.mod_id {
                        return Err(PlannerError::ContentOwnerMismatch {
                            mod_id: mod_intent.mod_id,
                            content_owner: content.package.clone(),
                        });
                    }
                }

                let target_sources = target_mods.entry(operation.target.clone()).or_default();
                if target_sources.last() != Some(&mod_intent.mod_id) {
                    target_sources.push(mod_intent.mod_id.clone());
                }
                if operation.target_is_optional {
                    optional_target_operations.push(operations.len());
                }
                operations.push(PatchOperation {
                    source_mod: mod_intent.mod_id.clone(),
                    target: operation.target,
                    action: operation.action,
                });
            }
        }

        let conflicts = target_mods
            .into_iter()
            .filter_map(|(target, mods)| (mods.len() > 1).then_some(Conflict { target, mods }))
            .collect();

        Ok(PlanOutcome {
            plan: PatchPlan::new_with_optional_targets(
                installation,
                operations,
                optional_target_operations,
            )?,
            conflicts,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use moogle_domain::{ContentRef, Digest, VirtualPath};

    fn replacement(mod_id: &ModId, target: &str, size: u64) -> ModOperationIntent {
        ModOperationIntent {
            target: AssetTarget::Path(VirtualPath::new(target).expect("valid target")),
            action: PatchAction::Replace(ContentRef {
                package: mod_id.clone(),
                path: VirtualPath::new("files/replacement.bin").expect("valid content path"),
                size,
                digest: Digest::new([0; 32]),
            }),
            target_is_optional: false,
        }
    }

    #[test]
    fn orders_by_priority_then_mod_id() {
        let high = ModId::new("z.high").expect("valid ID");
        let low = ModId::new("a.low").expect("valid ID");
        let outcome = PatchPlanner::plan(
            InstallationId::new(),
            vec![
                ModIntent {
                    mod_id: high.clone(),
                    priority: 10,
                    operations: vec![replacement(&high, "asset.bin", 2)],
                },
                ModIntent {
                    mod_id: low.clone(),
                    priority: 0,
                    operations: vec![replacement(&low, "other.bin", 3)],
                },
            ],
        )
        .expect("planning should succeed");

        assert_eq!(outcome.plan.operations()[0].source_mod, low);
        assert_eq!(outcome.plan.operations()[1].source_mod, high);
        assert_eq!(outcome.plan.required_staging_bytes(), 5);
    }

    #[test]
    fn preserves_optional_target_markers_in_plan_order() {
        let mod_id = ModId::new("test.optional").unwrap();
        let mut operation = replacement(&mod_id, "optional.bin", 1);
        operation.target_is_optional = true;
        let outcome = PatchPlanner::plan(
            InstallationId::new(),
            vec![ModIntent {
                mod_id,
                priority: 0,
                operations: vec![operation],
            }],
        )
        .unwrap();
        assert!(outcome.plan.target_is_optional(0));
    }

    #[test]
    fn reports_cross_mod_target_conflicts() {
        let first = ModId::new("z.first").expect("valid ID");
        let second = ModId::new("a.second").expect("valid ID");
        let outcome = PatchPlanner::plan(
            InstallationId::new(),
            vec![
                ModIntent {
                    mod_id: second.clone(),
                    priority: 1,
                    operations: vec![replacement(&second, "same.bin", 1)],
                },
                ModIntent {
                    mod_id: first.clone(),
                    priority: 0,
                    operations: vec![replacement(&first, "same.bin", 1)],
                },
            ],
        )
        .expect("planning should succeed");

        assert_eq!(outcome.conflicts.len(), 1);
        assert_eq!(outcome.conflicts[0].mods, vec![first, second]);
    }

    #[test]
    fn rejects_unbounded_operation_counts_before_flattening() {
        let mod_id = ModId::new("large.mod").expect("valid ID");
        let operation = replacement(&mod_id, "asset.bin", 1);
        let result = PatchPlanner::plan(
            InstallationId::new(),
            vec![ModIntent {
                mod_id,
                priority: 0,
                operations: vec![operation; MAX_PLAN_OPERATIONS + 1],
            }],
        );

        assert!(matches!(
            result,
            Err(PlannerError::TooManyOperations { .. })
        ));
    }

    #[test]
    fn rejects_content_owned_by_another_package() {
        let owner = ModId::new("a.owner").expect("valid ID");
        let intruder = ModId::new("b.intruder").expect("valid ID");
        let result = PatchPlanner::plan(
            InstallationId::new(),
            vec![ModIntent {
                mod_id: intruder,
                priority: 0,
                operations: vec![replacement(&owner, "asset.bin", 1)],
            }],
        );

        assert!(matches!(
            result,
            Err(PlannerError::ContentOwnerMismatch { .. })
        ));
    }
}
