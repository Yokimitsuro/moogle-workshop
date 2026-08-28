//! Stable contracts between the game-independent core and game adapters.

use khmm_domain::{
    AdapterId, AssetTarget, ContentRef, Digest, GameInstallation, HostPlatform, PatchPlan,
};
use khmm_transaction::StagedBuild;
use std::io::{Read, Seek};
use std::path::{Path, PathBuf};
use thiserror::Error;

/// Trait object for bounded game streams that support seeking.
pub trait ReadSeek: Read + Seek + Send {}

impl<T> ReadSeek for T where T: Read + Seek + Send {}

/// Trait object for immutable mod content streams.
pub trait ReadStream: Read + Send {}

impl<T> ReadStream for T where T: Read + Send {}

/// High-level capabilities explicitly advertised by an adapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AdapterCapabilities {
    /// Existing assets can be replaced.
    pub replace_assets: bool,
    /// New assets can be added to supported containers.
    pub add_assets: bool,
    /// Existing assets can be removed safely.
    pub remove_assets: bool,
}

/// Static metadata for one adapter implementation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdapterDescriptor {
    /// Stable implementation identity.
    pub id: AdapterId,
    /// User-facing adapter name.
    pub display_name: String,
    /// Shared container or engine family.
    pub family: String,
    /// Operations this adapter can validate and build.
    pub capabilities: AdapterCapabilities,
}

/// Bounded discovery inputs supplied by the application.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DetectionContext {
    /// Host operating system.
    pub host: HostPlatform,
    /// Explicit roots that adapters are allowed to inspect.
    pub search_roots: Vec<PathBuf>,
}

/// Metadata for one asset without materializing its content.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssetMetadata {
    /// Adapter-resolvable target.
    pub target: AssetTarget,
    /// Logical uncompressed size when known.
    pub size: Option<u64>,
    /// Content digest when available without full extraction.
    pub digest: Option<Digest>,
}

/// Read-only view of original game assets.
pub trait GameSource: Send + Sync {
    /// Installation backing this source.
    fn installation(&self) -> &GameInstallation;

    /// Lists metadata only; implementations must not extract complete assets as a side effect.
    fn assets(&self) -> Result<Vec<AssetMetadata>, AdapterError>;

    /// Opens one bounded original asset stream.
    fn open_asset(&self, target: &AssetTarget) -> Result<Box<dyn ReadSeek>, AdapterError>;
}

/// Supplies immutable content from enabled local mod packages.
pub trait ContentProvider: Send + Sync {
    /// Opens one content object after verifying package ownership and metadata.
    fn open(&self, content: &ContentRef) -> Result<Box<dyn ReadStream>, AdapterError>;
}

/// Progress event emitted by detection, building, validation, or installation preparation.
#[derive(Debug, Clone, PartialEq)]
pub struct ProgressEvent {
    /// Stable phase name suitable for logs.
    pub phase: &'static str,
    /// User-facing detail.
    pub message: String,
    /// Optional completion fraction in the inclusive range 0.0..=1.0.
    pub fraction: Option<f32>,
}

/// Receives progress without coupling adapters to a UI framework.
pub trait ProgressSink: Send + Sync {
    /// Reports one event.
    fn report(&self, event: ProgressEvent);
}

/// Cooperative cancellation boundary.
pub trait CancellationSignal: Send + Sync {
    /// Returns true after the caller requests cancellation.
    fn is_cancelled(&self) -> bool;
}

/// All immutable inputs required to build staged container output.
pub struct BuildRequest<'a> {
    /// Positively identified target installation.
    pub installation: &'a GameInstallation,
    /// Read-only access to original assets.
    pub source: &'a dyn GameSource,
    /// Deterministic, game-independent operations.
    pub plan: &'a PatchPlan,
    /// Streaming access to mod content.
    pub content: &'a dyn ContentProvider,
    /// Transaction-owned staging directory.
    pub staging_root: &'a Path,
    /// Progress receiver.
    pub progress: &'a dyn ProgressSink,
    /// Cooperative cancellation signal.
    pub cancellation: &'a dyn CancellationSignal,
}

/// Validation severity for staged output.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValidationSeverity {
    /// Informational observation.
    Information,
    /// Recoverable concern disclosed to the user.
    Warning,
    /// Output cannot be installed.
    Error,
}

/// One adapter-specific validation observation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationIssue {
    /// Stable machine-readable code.
    pub code: String,
    /// Severity controlling installation eligibility.
    pub severity: ValidationSeverity,
    /// User-facing explanation.
    pub message: String,
}

/// Complete validation result for staged adapter output.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ValidationReport {
    /// Adapter-specific observations.
    pub issues: Vec<ValidationIssue>,
}

impl ValidationReport {
    /// Returns true when no error-severity issue blocks installation.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.issues
            .iter()
            .all(|issue| issue.severity != ValidationSeverity::Error)
    }
}

/// Failure while detecting, reading, building, or validating a game.
#[derive(Debug, Error)]
pub enum AdapterError {
    /// A filesystem or bounded stream operation failed.
    #[error(transparent)]
    Io(#[from] std::io::Error),
    /// The selected build, operation, or flag is not supported by this adapter.
    #[error("unsupported adapter operation: {0}")]
    Unsupported(String),
    /// Detection evidence no longer matches the installation.
    #[error("installation is invalid or changed: {0}")]
    InvalidInstallation(String),
    /// The user cancelled the operation at a safe boundary.
    #[error("adapter operation cancelled")]
    Cancelled,
    /// Adapter-specific failure that does not expose implementation details to the domain.
    #[error("adapter failed: {0}")]
    Other(String),
}

/// Isolated implementation for one game/container family.
pub trait GameAdapter: Send + Sync {
    /// Returns static metadata and advertised capabilities.
    fn descriptor(&self) -> &AdapterDescriptor;

    /// Detects installations using only explicitly supplied roots.
    fn detect(&self, context: &DetectionContext) -> Result<Vec<GameInstallation>, AdapterError>;

    /// Opens an immutable view after revalidating installation evidence.
    fn open_source(
        &self,
        installation: &GameInstallation,
    ) -> Result<Box<dyn GameSource>, AdapterError>;

    /// Builds affected containers under the transaction staging root.
    fn build(&self, request: &BuildRequest<'_>) -> Result<StagedBuild, AdapterError>;

    /// Validates staged output without changing the installation.
    fn validate(
        &self,
        installation: &GameInstallation,
        build: &StagedBuild,
    ) -> Result<ValidationReport, AdapterError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn warnings_do_not_block_installation() {
        let report = ValidationReport {
            issues: vec![ValidationIssue {
                code: "test.warning".to_owned(),
                severity: ValidationSeverity::Warning,
                message: "synthetic warning".to_owned(),
            }],
        };
        assert!(report.is_valid());
    }

    #[test]
    fn errors_block_installation() {
        let report = ValidationReport {
            issues: vec![ValidationIssue {
                code: "test.error".to_owned(),
                severity: ValidationSeverity::Error,
                message: "synthetic error".to_owned(),
            }],
        };
        assert!(!report.is_valid());
    }
}
