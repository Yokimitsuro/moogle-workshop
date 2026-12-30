//! Joins the mods in one plan.

use crate::error::PlannerError;
use crate::intent::{ModIntent, sort_by_precedence};
use moogle_domain::{AssetTarget, InstallationId, ModId, PatchOperation, PatchPlan};
use std::collections::BTreeMap;

/// Hard limit applied before flattening operations into a plan.
pub const MAX_PLAN_OPERATIONS: usize = 100_000;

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
