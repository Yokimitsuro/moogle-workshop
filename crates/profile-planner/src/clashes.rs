//! The mods of a profile that change the same files.

use moogle_domain::ProfileId;
use moogle_library::ModLibrary;
use moogle_mod_package::PackageLimits;
use moogle_planner::{Clash, find_clashes};
use moogle_profile_resolver::ProfileResolver;

use crate::error::ProfilePlanningError;
use crate::plan::{intent, open, record_of};

/// It only reads the list of changes of each mod, not their files, so it is fast.
pub fn profile_clashes(
    library: &ModLibrary,
    profile_id: ProfileId,
    limits: &PackageLimits,
) -> Result<Vec<Clash>, ProfilePlanningError> {
    let resolution = ProfileResolver::resolve(library, profile_id)?;
    if !resolution.can_plan() || resolution.ordered.len() < 2 {
        return Ok(Vec::new());
    }
    let mut intents = Vec::with_capacity(resolution.ordered.len());
    for selection in &resolution.ordered {
        let package = open(record_of(library, selection), limits)?;
        let mut variants = package.manifest().variants.iter();
        if let Some(variant) = variants.find(|variant| variant.id == selection.variant_id) {
            intents.push(intent(selection, variant));
        }
    }
    Ok(find_clashes(intents))
}
