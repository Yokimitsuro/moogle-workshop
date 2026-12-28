//! Safe, streaming access to local `.khmod` packages.

mod error;
mod manifest;
mod package;
mod presentation;
mod reader;
pub use presentation::{MAX_ICON_BYTES, PackagePresentation, PresentationImage, image_mime};

pub use error::{ManifestError, PackageError};
pub use manifest::{
    ArchiveEntryActionSpec, ArchiveEntryRecipeSpec, ArchiveRecipeSpec, ArchiveSelectorSpec,
    ConflictSpec, DependencySpec, ListPatchKindSpec, MessageLanguageSpec, MessagePatchFormatSpec,
    ModManifest, OpaqueTarget, OperationSpec, OptionalOperationGroup, PathTarget, TargetSpec,
    VariantManifest,
};
pub use package::ModPackage;

/// Required root manifest name.
pub const MANIFEST_NAME: &str = "khmod.toml";
/// Current manifest schema version.
pub const FORMAT_VERSION: u32 = 4;
/// Oldest package schema accepted for simple file operations.
pub const MIN_FORMAT_VERSION: u32 = 1;

/// Resource limits applied before any package content is trusted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageLimits {
    /// Maximum compressed package size on disk.
    pub max_archive_bytes: u64,
    /// Maximum number of ZIP entries, including directories.
    pub max_entries: usize,
    /// Maximum manifest size.
    pub max_manifest_bytes: u64,
    /// Maximum uncompressed size of one entry.
    pub max_entry_bytes: u64,
    /// Maximum sum of declared uncompressed entry sizes.
    pub max_total_uncompressed_bytes: u64,
    /// Maximum integer ratio between uncompressed and compressed entry sizes.
    pub max_compression_ratio: u64,
}

impl Default for PackageLimits {
    fn default() -> Self {
        Self {
            max_archive_bytes: 17 * 1024 * 1024 * 1024,
            max_entries: 50_000,
            // A translated legacy manifest can expand substantially because
            // every normalized operation records its target, size and digest.
            // Keep this bounded, but large enough for the importer's existing
            // 50,000-asset budget instead of rejecting valid inventories.
            max_manifest_bytes: 64 * 1024 * 1024,
            max_entry_bytes: 16 * 1024 * 1024 * 1024,
            max_total_uncompressed_bytes: 17 * 1024 * 1024 * 1024,
            // Deflate cannot shrink data any further than this, so only a false
            // size is refused. Game files that are mostly empty come close to it,
            // and the size limits above already bound what is written.
            max_compression_ratio: 1_032,
        }
    }
}
