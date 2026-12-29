//! What can be wrong in the library.

use moogle_domain::{EditionId, GameId, ModId, ProfileId};
use semver::Version;
use std::path::PathBuf;
use thiserror::Error;

use crate::limits::MAX_DISPLAY_TEXT_BYTES;

/// Failure while validating or changing local library state.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum LibraryError {
    /// The variant belongs to another game, even when the edition is shared.
    #[error("variant '{variant}' does not support game '{game}'")]
    IncompatibleGame { variant: String, game: GameId },
    /// State was written by an unsupported schema.
    #[error("unsupported library schema version {0}")]
    UnsupportedSchema(u32),
    /// A bounded collection exceeded its resource limit.
    #[error("{field} exceeds its maximum of {maximum} entries")]
    TooManyEntries {
        /// Collection being validated.
        field: &'static str,
        /// Maximum supported entries.
        maximum: usize,
    },
    /// User-facing text was empty or too long.
    #[error("{field} must contain between 1 and {MAX_DISPLAY_TEXT_BYTES} bytes")]
    InvalidDisplayText {
        /// Field being validated.
        field: &'static str,
    },
    /// Package path was relative, too long, or not a `.khmod` file.
    #[error("package path must be an absolute .khmod file path: {0}")]
    InvalidPackagePath(PathBuf),
    /// The folder of a game was relative or too long.
    #[error("game folder must be an absolute path: {0}")]
    InvalidInstallation(PathBuf),
    /// Package contained no authors.
    #[error("package must contain at least one author")]
    MissingAuthors,
    /// Package contained no usable variants.
    #[error("package must contain at least one variant")]
    MissingVariants,
    /// Package-local variant identifier was malformed.
    #[error("invalid package variant identifier '{0}'")]
    InvalidVariantId(String),
    /// A repeated package, profile, variant, or relationship was found.
    #[error("duplicate {kind} '{value}'")]
    Duplicate {
        /// Kind of repeated value.
        kind: &'static str,
        /// Display form of the repeated value.
        value: String,
    },
    /// Referenced package is not present in the library.
    #[error("package '{0}@{1}' is not present in the library")]
    UnknownPackage(ModId, Version),
    /// Referenced profile does not exist.
    #[error("profile '{0}' does not exist")]
    UnknownProfile(ProfileId),
    /// Referenced variant does not exist in the selected package.
    #[error("variant '{variant}' does not exist in package '{package}@{version}'")]
    UnknownVariant {
        /// Package identity.
        package: ModId,
        /// Package version.
        version: Version,
        /// Variant identity.
        variant: String,
    },
    /// The selected variant explicitly excludes the profile edition.
    #[error("variant '{variant}' does not support edition '{edition}'")]
    IncompatibleVariant {
        /// Variant identity.
        variant: String,
        /// Profile edition.
        edition: EditionId,
    },
    /// A release of the same mod is already assigned to the profile.
    #[error("mod '{0}' is already assigned to the profile")]
    ModAlreadyAssigned(ModId),
    /// A profile does not contain the requested mod.
    #[error("mod '{0}' is not assigned to the profile")]
    ModNotAssigned(ModId),
    /// A selected package variant does not declare the requested option.
    #[error("option '{option}' does not exist in variant '{variant}'")]
    UnknownOption { variant: String, option: String },
    /// A package cannot be removed while a profile references it.
    #[error("package '{0}@{1}' is still used by a profile")]
    PackageInUse(ModId, Version),
    /// A package declared a dependency or conflict against itself.
    #[error("package '{mod_id}' cannot declare itself as a {kind}")]
    SelfRelation {
        /// Relationship kind.
        kind: &'static str,
        /// Package identity.
        mod_id: ModId,
    },
}
