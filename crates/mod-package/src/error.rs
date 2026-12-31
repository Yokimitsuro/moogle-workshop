//! What can be wrong in a mod.

use moogle_domain::{AssetTarget, Digest, ModId, VirtualPath};
use thiserror::Error;

use crate::MANIFEST_NAME;

/// Semantic error in a parsed manifest.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ManifestError {
    /// The schema version is not supported.
    #[error("unsupported khmod format version {0}")]
    UnsupportedVersion(u32),
    /// A required display field is blank.
    #[error("manifest field '{0}' cannot be blank")]
    EmptyText(&'static str),
    /// A display field is unexpectedly large.
    #[error("manifest field '{field}' cannot exceed {maximum} bytes")]
    TextTooLong {
        /// Field name.
        field: &'static str,
        /// Maximum bytes.
        maximum: usize,
    },
    /// No package authors were declared.
    #[error("manifest must contain at least one author")]
    MissingAuthors,
    /// No game variants were declared.
    #[error("manifest must contain at least one variant")]
    MissingVariants,
    /// The package depends on itself.
    #[error("a package cannot depend on itself")]
    SelfDependency,
    /// The package conflicts with itself.
    #[error("a package cannot conflict with itself")]
    SelfConflict,
    /// A dependency was declared more than once.
    #[error("dependency '{0}' is declared more than once")]
    DuplicateDependency(ModId),
    /// A conflict was declared more than once.
    #[error("conflict '{0}' is declared more than once")]
    DuplicateConflict(ModId),
    /// Variant identity is not portable.
    #[error("variant identifier '{0}' is invalid")]
    InvalidVariantId(String),
    /// An optional operation-group identity is not portable.
    #[error("optional group identifier '{0}' is invalid")]
    InvalidOptionalGroupId(String),
    /// A variant identity was repeated.
    #[error("variant '{0}' is declared more than once")]
    DuplicateVariant(String),
    /// An optional operation-group identity was repeated within a variant.
    #[error("variant '{variant}' declares optional group '{group}' more than once")]
    DuplicateOptionalGroup { variant: String, group: String },
    /// A variant does not identify a game.
    #[error("variant '{0}' must target at least one game")]
    VariantWithoutGame(String),
    /// A variant contains no work.
    #[error("variant '{0}' must contain at least one operation")]
    VariantWithoutOperations(String),
    /// An optional operation group contains no work.
    #[error("optional group '{group}' in variant '{variant}' must contain at least one operation")]
    EmptyOptionalGroup { variant: String, group: String },
    /// A variant targets the same asset more than once.
    #[error("variant '{variant}' targets {target:?} more than once")]
    DuplicateTarget {
        /// Variant containing the duplicate.
        variant: String,
        /// Duplicated asset.
        target: AssetTarget,
    },
    /// Mod content was placed outside the reserved root.
    #[error("content source '{0}' must be under content/")]
    ContentOutsideRoot(VirtualPath),
    /// Declared content exceeds package limits.
    #[error("content '{path}' is {actual} bytes; maximum is {maximum}")]
    ContentTooLarge {
        /// Content path.
        path: VirtualPath,
        /// Declared size.
        actual: u64,
        /// Allowed size.
        maximum: u64,
    },
    /// One content source has conflicting declarations.
    #[error("content source '{0}' has inconsistent size or digest declarations")]
    InconsistentContent(VirtualPath),
    /// Structured recipes require the version-two manifest schema.
    #[error("archive recipes require khmod format version 2")]
    RecipeRequiresVersion2,
    /// Copying original game content requires package format version 4.
    #[error("copying original game content requires package format version 4")]
    OriginalCopyRequiresVersion4,
    /// Several patches for the same part of an archive require version 5.
    #[error("several patches for one archive entry require package format version 5")]
    SeveralPatchesRequireVersion5,
    /// Partitioned paths require the version-two manifest schema.
    #[error("partitioned path targets require khmod format version 2")]
    PartitionRequiresVersion2,
    /// Optional operation groups require schema version three.
    #[error("optional operation groups require khmod format version 3")]
    OptionalGroupsRequireVersion3,
    /// Options that exclude each other require version 6.
    #[error("only_one_of requires package format version 6")]
    OnlyOneOfRequiresVersion6,
    /// The page of a dependency requires version 6.
    #[error("the url of a dependency requires package format version 6")]
    DependencyUrlRequiresVersion6,
    /// The page of a dependency is not a web address.
    #[error("the url of dependency '{0}' is not an https address")]
    InvalidDependencyUrl(ModId),
    /// A recipe contains no mutations.
    #[error("archive recipe must contain at least one entry mutation")]
    EmptyRecipe,
    /// An area-script action contains no declarative sources.
    #[error("area-data script action must contain at least one source")]
    EmptyAreaDataScript,
    /// A synthesis patch action contains no declarative sources.
    #[error("synthesis patch action must contain at least one source")]
    EmptySynthesisPatch,
    /// A multi-source list patch contains no declarative sources.
    #[error("list patch set must contain at least one source")]
    EmptyListPatchSet,
    /// Recursive archive nesting exceeds the validated limit.
    #[error("archive recipe nesting exceeds the supported depth")]
    RecipeTooDeep,
    /// Total recursive entry mutations exceed the validated limit.
    #[error("archive recipe contains too many entry mutations")]
    RecipeTooLarge,
    /// Two mutations select the same entry in one parent archive.
    #[error("archive recipe selects the same entry more than once")]
    DuplicateRecipeSelector,
    /// A symbolic archive name is not representable as four ASCII bytes.
    #[error("archive recipe entry name '{0}' must contain one to four printable ASCII bytes")]
    InvalidRecipeName(String),
    /// An IMGZ recipe used a named selector or a non-replacement action.
    #[error("IMGZ recipes only support position-selected image replacements")]
    InvalidImgzRecipe,
    /// A BAR recipe used a selector belonging to another archive format.
    #[error("BAR recipes only support position or numeric-kind-and-name selectors")]
    InvalidBarRecipe,
    /// A BBS ARC recipe used an incompatible selector or entry action.
    #[error("BBS ARC recipes only support name-selected replacements or nested BBS ARC transforms")]
    InvalidBbsArcRecipe,
}

/// Structural, resource-limit, manifest, or content-integrity failure.
#[derive(Debug, Error)]
pub enum PackageError {
    /// Filesystem or output writer failure.
    #[error(transparent)]
    Io(#[from] std::io::Error),
    /// Invalid or unsupported ZIP structure.
    #[error(transparent)]
    Zip(#[from] zip::result::ZipError),
    /// Manifest was not valid UTF-8.
    #[error(transparent)]
    ManifestUtf8(#[from] std::string::FromUtf8Error),
    /// Manifest TOML did not match the strict schema.
    #[error(transparent)]
    ManifestToml(#[from] toml::de::Error),
    /// Manifest semantics were invalid.
    #[error(transparent)]
    Manifest(#[from] ManifestError),
    /// Compressed archive size exceeds limits.
    #[error("archive is {actual} bytes; maximum is {maximum}")]
    ArchiveTooLarge {
        /// Actual archive bytes.
        actual: u64,
        /// Allowed archive bytes.
        maximum: u64,
    },
    /// ZIP entry count exceeds limits.
    #[error("archive contains {actual} entries; maximum is {maximum}")]
    TooManyEntries {
        /// Actual entries.
        actual: usize,
        /// Allowed entries.
        maximum: usize,
    },
    /// Root manifest is missing.
    #[error("archive does not contain {MANIFEST_NAME}")]
    MissingManifest,
    /// Root manifest exceeds limits.
    #[error("manifest is {actual} bytes; maximum is {maximum}")]
    ManifestTooLarge {
        /// Actual manifest bytes.
        actual: u64,
        /// Allowed manifest bytes.
        maximum: u64,
    },
    /// Backslashes make an archive entry ambiguous across hosts.
    #[error("archive entry '{0}' uses a backslash separator")]
    AmbiguousSeparator(String),
    /// An entry could escape or alias its virtual root.
    #[error("archive entry '{0}' is not a safe virtual path")]
    UnsafeEntryPath(String),
    /// Entry names collide under case-insensitive comparison.
    #[error("archive contains a duplicate or case-colliding entry '{0}'")]
    DuplicateEntry(VirtualPath),
    /// Symlink or special-file entries are forbidden.
    #[error("archive entry '{0}' is not a regular file or directory")]
    UnsupportedEntryKind(VirtualPath),
    /// Compression method is outside the v1 allowlist.
    #[error("archive entry '{path}' uses unsupported compression method {method}")]
    UnsupportedCompression {
        /// Entry path.
        path: VirtualPath,
        /// ZIP compression method.
        method: String,
    },
    /// Entry exceeds the per-entry size limit.
    #[error("archive entry '{path}' is {actual} bytes; maximum is {maximum}")]
    EntryTooLarge {
        /// Entry path.
        path: VirtualPath,
        /// Actual uncompressed bytes.
        actual: u64,
        /// Allowed bytes.
        maximum: u64,
    },
    /// Sum of uncompressed sizes exceeds limits.
    #[error("archive expands to {actual} bytes; maximum is {maximum}")]
    TotalUncompressedTooLarge {
        /// Actual declared total.
        actual: u64,
        /// Allowed total.
        maximum: u64,
    },
    /// Compression ratio suggests a decompression bomb.
    #[error(
        "archive entry '{path}' expands from {compressed} to {uncompressed} bytes; maximum ratio is {maximum}:1"
    )]
    CompressionRatioExceeded {
        /// Entry path.
        path: VirtualPath,
        /// Declared uncompressed bytes.
        uncompressed: u64,
        /// Declared compressed bytes.
        compressed: u64,
        /// Allowed ratio.
        maximum: u64,
    },
    /// An entry is outside the v1 manifest/content/media layout.
    #[error("archive entry '{0}' is not allowed by khmod v1")]
    UnsupportedEntry(VirtualPath),
    /// Manifest references content not present in the archive.
    #[error("manifest content '{0}' is missing from the archive")]
    MissingContent(VirtualPath),
    /// Archive contains hidden content not referenced by an operation.
    #[error("archive content '{0}' is not declared by the manifest")]
    UndeclaredContent(VirtualPath),
    /// Archive entry size differs from the manifest.
    #[error("content '{path}' is {actual} bytes; manifest declares {expected}")]
    ContentSizeMismatch {
        /// Content path.
        path: VirtualPath,
        /// Manifest size.
        expected: u64,
        /// Stream or ZIP size.
        actual: u64,
    },
    /// Content digest differs from the manifest.
    #[error("content '{path}' has SHA-256 {actual}; manifest declares {expected}")]
    ContentDigestMismatch {
        /// Content path.
        path: VirtualPath,
        /// Manifest digest.
        expected: Digest,
        /// Stream digest.
        actual: Digest,
    },
    /// Streaming size counter overflowed.
    #[error("content size overflowed u64")]
    ContentSizeOverflow,
    /// Requested content belongs to another package.
    #[error("content belongs to package '{actual}', expected '{expected}'")]
    WrongPackage {
        /// Validated package ID.
        expected: ModId,
        /// Supplied content package ID.
        actual: ModId,
    },
    /// Domain content metadata differs from the validated manifest.
    #[error("content reference for '{0}' differs from the validated manifest")]
    ContentReferenceMismatch(VirtualPath),
}
