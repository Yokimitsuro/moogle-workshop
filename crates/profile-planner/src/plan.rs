//! From a profile to the list of changes in the game.

use moogle_domain::{InstallationId, ProfileId};
use moogle_library::{ModLibrary, PackageRecord};
use moogle_mod_package::{ModPackage, PackageError, PackageLimits, VariantManifest};
use moogle_planner::{ModIntent, ModOperationIntent, PatchPlanner, PlanOutcome};
use moogle_profile_resolver::{ProfileResolver, ResolutionReport, ResolvedSelection};

use crate::error::ProfilePlanningError;
use crate::packages::ProfilePackages;
use crate::record::package_record;

#[derive(Debug)]
pub struct ProfilePlan {
    /// The order of the mods, and what is missing.
    pub resolution: ResolutionReport,
    /// There is no plan when something is missing.
    pub outcome: Option<PlanOutcome>,
    /// The packages of the enabled mods.
    pub packages: ProfilePackages,
}

/// Verifies the enabled mods of a profile and joins their changes. It does not touch the game.
pub fn prepare_profile_plan(
    library: &ModLibrary,
    profile_id: ProfileId,
    installation: InstallationId,
    limits: &PackageLimits,
) -> Result<ProfilePlan, ProfilePlanningError> {
    prepare_profile_plan_with_progress(library, profile_id, installation, limits, &mut |_, _| true)
}

/// The same, with progress. If `progress` returns `false`, it stops.
pub fn prepare_profile_plan_with_progress(
    library: &ModLibrary,
    profile_id: ProfileId,
    installation: InstallationId,
    limits: &PackageLimits,
    progress: &mut dyn FnMut(u64, u64) -> bool,
) -> Result<ProfilePlan, ProfilePlanningError> {
    let prepared = read_profile_plan(library, profile_id, installation, limits)?;
    prepared.packages.verify(&|_| true, progress)?;
    Ok(prepared)
}

/// The same, but it only reads what the mods say. Their files can take minutes, so
/// [`ProfilePackages::verify`] checks them later, if they are going to be used.
pub fn read_profile_plan(
    library: &ModLibrary,
    profile_id: ProfileId,
    installation: InstallationId,
    limits: &PackageLimits,
) -> Result<ProfilePlan, ProfilePlanningError> {
    let resolution = ProfileResolver::resolve(library, profile_id)?;
    let mut packages = ProfilePackages::default();
    if !resolution.can_plan() {
        return Ok(ProfilePlan {
            resolution,
            outcome: None,
            packages,
        });
    }
    let mut intents = Vec::with_capacity(resolution.ordered.len());
    for selection in &resolution.ordered {
        let record = record_of(library, selection);
        let package = open(record, limits)?;
        let variants = &package.manifest().variants;
        if let Some(variant) = variants
            .iter()
            .find(|variant| variant.id == selection.variant_id)
        {
            intents.push(intent(selection, variant));
        }
        packages.add(package, &selection.variant_id)?;
    }
    Ok(ProfilePlan {
        resolution,
        outcome: Some(PatchPlanner::plan(installation, intents)?),
        packages,
    })
}

pub(crate) fn record_of<'a>(
    library: &'a ModLibrary,
    selection: &ResolvedSelection,
) -> &'a PackageRecord {
    library
        .packages
        .iter()
        .find(|record| record.key == selection.package)
        .expect("resolved selections reference validated library packages")
}

fn access_error(record: &PackageRecord, source: PackageError) -> ProfilePlanningError {
    ProfilePlanningError::PackageAccess {
        mod_id: record.key.mod_id.clone(),
        version: record.key.version.clone(),
        source: Box::new(source),
    }
}

/// Opens a package and checks that it is still the one that the library knows.
pub(crate) fn open(
    record: &PackageRecord,
    limits: &PackageLimits,
) -> Result<ModPackage, ProfilePlanningError> {
    let package =
        ModPackage::open(&record.path, limits).map_err(|source| access_error(record, source))?;
    if package_record(&package) != *record {
        return Err(ProfilePlanningError::PackageMetadataChanged {
            mod_id: record.key.mod_id.clone(),
            version: record.key.version.clone(),
        });
    }
    Ok(package)
}

/// The changes of a mod, with the optional parts that the profile enables.
pub(crate) fn intent(selection: &ResolvedSelection, variant: &VariantManifest) -> ModIntent {
    let mod_id = &selection.package.mod_id;
    let optional = variant
        .optional_groups
        .iter()
        .filter(|group| selection.enabled_options.contains(&group.id))
        .flat_map(|group| &group.operations);
    ModIntent {
        mod_id: mod_id.clone(),
        priority: selection.priority,
        operations: variant
            .operations
            .iter()
            .chain(optional)
            .map(|operation| ModOperationIntent {
                target: operation.target(),
                action: operation.action(mod_id),
                target_is_optional: operation.target_is_optional(),
            })
            .collect(),
    }
}
