//! Why a profile could not be prepared.

use moogle_domain::ModId;
use moogle_mod_package::PackageError;
use moogle_planner::PlannerError;
use moogle_profile_resolver::ResolverError;
use semver::Version;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ProfilePlanningError {
    #[error(transparent)]
    Resolution(#[from] ResolverError),
    #[error("package '{mod_id}' {version} could not be opened or verified: {source}")]
    PackageAccess {
        mod_id: ModId,
        version: Version,
        #[source]
        source: Box<PackageError>,
    },
    #[error("package '{mod_id}' {version} changed since it was imported")]
    PackageMetadataChanged { mod_id: ModId, version: Version },
    #[error("package '{mod_id}' {version} no longer contains variant '{variant_id}'")]
    MissingVariant {
        mod_id: ModId,
        version: Version,
        variant_id: String,
    },
    #[error(
        "Store-restricted mods require verified store evidence; this installation has not been authorized."
    )]
    StoreRestricted,
    #[error("Mod does not match this installation fingerprint.")]
    OtherBuild,
    #[error(transparent)]
    Planner(#[from] PlannerError),
}
