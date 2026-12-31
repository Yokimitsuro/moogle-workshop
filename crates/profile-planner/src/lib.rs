//! Prepares a profile: verifies its mods and says what they change in the game.

mod clashes;
mod error;
mod packages;
mod plan;
mod record;
#[cfg(test)]
mod tests;

pub use clashes::profile_clashes;
pub use error::ProfilePlanningError;
pub use packages::ProfilePackages;
pub use plan::{
    ProfilePlan, prepare_profile_plan, prepare_profile_plan_with_progress, read_profile_plan,
};
pub use record::package_record;
