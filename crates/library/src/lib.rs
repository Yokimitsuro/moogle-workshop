//! Validated, serializable local mod library and profile model.

mod error;
mod library;
mod limits;
mod mod_changes;
mod package;
mod profile;
mod profile_changes;
mod releases;
#[cfg(test)]
mod tests;
mod validate;

pub use error::LibraryError;
pub use library::ModLibrary;
pub use limits::LIBRARY_SCHEMA_VERSION;
pub use package::{
    PackageConflict, PackageDependency, PackageKey, PackageOption, PackageRecord, PackageVariant,
};
pub use profile::{ListedMod, ModProfile, MoveDirection, ProfileMod};
pub use releases::ReplacedReleases;
