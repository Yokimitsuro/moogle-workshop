//! Puts the mods of a profile in order and joins them in one plan.

mod clashes;
mod error;
mod intent;
mod plan;
#[cfg(test)]
mod tests;

pub use clashes::{Clash, find_clashes};
pub use error::PlannerError;
pub use intent::{ModIntent, ModOperationIntent};
pub use plan::{Conflict, MAX_PLAN_OPERATIONS, PatchPlanner, PlanOutcome};
