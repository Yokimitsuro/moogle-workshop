//! Read-only discovery of installed Epic Games Store products.

use moogle_domain::{DetectionEvidence, HostPlatform};
use moogle_product_catalog::{KH_PRODUCTS, KhProduct, product_by_epic_namespace};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use thiserror::Error;

/// The only three Epic product slots exposed by the manager.
pub const KH_EPIC_PRODUCTS: &[KhProduct] = KH_PRODUCTS;

/// Resource limits for Epic launcher metadata.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiscoveryLimits {
    /// Maximum `LauncherInstalled.dat` size.
    pub max_manifest_bytes: u64,
    /// Maximum installation entries accepted from one manifest.
    pub max_installations: usize,
}

impl Default for DiscoveryLimits {
    fn default() -> Self {
        Self {
            max_manifest_bytes: 16 * 1024 * 1024,
            max_installations: 10_000,
        }
    }
}

/// A non-fatal Epic metadata problem.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveryWarning {
    /// Manifest or install path involved.
    pub path: PathBuf,
    /// User-facing explanation.
    pub message: String,
}

/// One of the three products positively identified in Epic launcher metadata.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EpicProductInstallation {
    /// Canonical product slot.
    pub product: &'static KhProduct,
    /// Host on which metadata was inspected.
    pub host: HostPlatform,
    /// Existing product install root.
    pub root: PathBuf,
    /// Version reported by Epic.
    pub app_version: String,
    /// Epic application name used for launching.
    pub app_name: String,
    /// Epic artifact identity.
    pub artifact_id: String,
    /// Positive evidence used for product identification.
    pub evidence: Vec<DetectionEvidence>,
}

/// Complete bounded discovery result.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EpicDiscoveryReport {
    /// Launcher manifests that were read successfully.
    pub searched_manifests: Vec<PathBuf>,
    /// At most one result for each of the three product slots.
    pub installations: Vec<EpicProductInstallation>,
    /// Non-fatal parse, validation, or duplicate warnings.
    pub warnings: Vec<DiscoveryWarning>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct LauncherInstalled {
    installation_list: Vec<LauncherEntry>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct LauncherEntry {
    #[serde(default)]
    install_location: String,
    #[serde(default)]
    namespace_id: String,
    #[serde(default)]
    item_id: String,
    #[serde(default)]
    artifact_id: String,
    #[serde(default)]
    app_version: String,
    #[serde(default)]
    app_name: String,
}

#[derive(Debug, Error)]
enum MetadataError {
    #[error("cannot read metadata: {0}")]
    Io(#[from] std::io::Error),
    #[error("file is {actual} bytes; maximum is {maximum}")]
    TooLarge { actual: u64, maximum: u64 },
    #[error("metadata is not valid JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("manifest contains {actual} installations; maximum is {maximum}")]
    TooManyInstallations { actual: usize, maximum: usize },
    #[error("install location is not a bounded absolute path")]
    UnsafeInstallLocation,
    #[error("install location does not exist")]
    MissingInstallLocation,
    #[error("Epic app version is empty or exceeds 256 bytes")]
    InvalidVersion,
    #[error("Epic identity field is empty or exceeds 256 bytes")]
    InvalidIdentity,
}

/// Returns the current platform's conventional Epic launcher manifest paths.
#[must_use]
pub fn system_epic_manifests(host: &HostPlatform) -> Vec<PathBuf> {
    if !matches!(host, HostPlatform::Windows) {
        return Vec::new();
    }
    std::env::var_os("ProgramData")
        .map(PathBuf::from)
        .map(|root| {
            root.join("Epic")
                .join("UnrealEngineLauncher")
                .join("LauncherInstalled.dat")
        })
        .into_iter()
        .collect()
}

/// Auto-discovers Epic products and accepts extra manifest files as fallbacks.
#[must_use]
pub fn discover_epic_auto(
    host: HostPlatform,
    additional_manifests: &[PathBuf],
    limits: &DiscoveryLimits,
) -> EpicDiscoveryReport {
    let mut paths = system_epic_manifests(&host);
    paths.extend(additional_manifests.iter().cloned());
    discover_epic(host, &deduplicate_paths(paths), limits)
}

/// Discovers only known products from explicitly supplied launcher manifests.
#[must_use]
pub fn discover_epic(
    host: HostPlatform,
    manifest_paths: &[PathBuf],
    limits: &DiscoveryLimits,
) -> EpicDiscoveryReport {
    let mut report = EpicDiscoveryReport::default();
    let mut seen = BTreeMap::<&'static str, PathBuf>::new();
    for manifest_path in deduplicate_paths(manifest_paths.to_vec()) {
        if !manifest_path.is_file() {
            continue;
        }
        match read_manifest(&manifest_path, limits) {
            Ok(manifest) => {
                report.searched_manifests.push(manifest_path.clone());
                inspect_entries(
                    &host,
                    &manifest_path,
                    manifest.installation_list,
                    &mut seen,
                    &mut report,
                );
            }
            Err(error) => report.warnings.push(warning(manifest_path, error)),
        }
    }
    report
        .installations
        .sort_by(|left, right| left.product.id.cmp(right.product.id));
    report.searched_manifests.sort();
    report.warnings.sort_by(|left, right| {
        left.path
            .cmp(&right.path)
            .then(left.message.cmp(&right.message))
    });
    report
}

fn inspect_entries(
    host: &HostPlatform,
    manifest_path: &Path,
    entries: Vec<LauncherEntry>,
    seen: &mut BTreeMap<&'static str, PathBuf>,
    report: &mut EpicDiscoveryReport,
) {
    for entry in entries {
        let Some(product) = product_by_epic_namespace(&entry.namespace_id) else {
            continue;
        };
        match inspect_entry(host, manifest_path, product, entry) {
            Ok(installation) => {
                let root_key = canonical_or_original(installation.root.clone());
                if let Some(previous) = seen.get(product.id) {
                    report.warnings.push(DiscoveryWarning {
                        path: installation.root,
                        message: format!(
                            "duplicate Epic installation for {}; using {}",
                            product.id,
                            previous.display()
                        ),
                    });
                } else {
                    seen.insert(product.id, root_key);
                    report.installations.push(installation);
                }
            }
            Err(error) => report
                .warnings
                .push(warning(manifest_path.to_path_buf(), error)),
        }
    }
}

fn inspect_entry(
    host: &HostPlatform,
    manifest_path: &Path,
    product: &'static KhProduct,
    entry: LauncherEntry,
) -> Result<EpicProductInstallation, MetadataError> {
    if entry.install_location.is_empty() || entry.install_location.len() > 4096 {
        return Err(MetadataError::UnsafeInstallLocation);
    }
    let root = PathBuf::from(&entry.install_location);
    if !root.is_absolute() {
        return Err(MetadataError::UnsafeInstallLocation);
    }
    if !root.is_dir() {
        return Err(MetadataError::MissingInstallLocation);
    }
    if entry.app_version.is_empty() || entry.app_version.len() > 256 {
        return Err(MetadataError::InvalidVersion);
    }
    for identity in [&entry.app_name, &entry.artifact_id, &entry.item_id] {
        if identity.is_empty() || identity.len() > 256 {
            return Err(MetadataError::InvalidIdentity);
        }
    }

    let evidence = vec![
        DetectionEvidence {
            kind: "epic.namespace-id".to_owned(),
            path: manifest_path.to_path_buf(),
            observed: entry.namespace_id,
        },
        DetectionEvidence {
            kind: "epic.item-id".to_owned(),
            path: manifest_path.to_path_buf(),
            observed: entry.item_id,
        },
        DetectionEvidence {
            kind: "epic.app-version".to_owned(),
            path: manifest_path.to_path_buf(),
            observed: entry.app_version.clone(),
        },
        DetectionEvidence {
            kind: "epic.install-location".to_owned(),
            path: root.clone(),
            observed: entry.install_location,
        },
    ];

    Ok(EpicProductInstallation {
        product,
        host: host.clone(),
        root,
        app_version: entry.app_version,
        app_name: entry.app_name,
        artifact_id: entry.artifact_id,
        evidence,
    })
}

fn read_manifest(
    path: &Path,
    limits: &DiscoveryLimits,
) -> Result<LauncherInstalled, MetadataError> {
    let metadata = std::fs::metadata(path)?;
    if metadata.len() > limits.max_manifest_bytes {
        return Err(MetadataError::TooLarge {
            actual: metadata.len(),
            maximum: limits.max_manifest_bytes,
        });
    }
    let mut bytes = Vec::with_capacity(usize::try_from(metadata.len()).unwrap_or(0));
    File::open(path)?
        .take(limits.max_manifest_bytes.saturating_add(1))
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limits.max_manifest_bytes {
        return Err(MetadataError::TooLarge {
            actual: bytes.len() as u64,
            maximum: limits.max_manifest_bytes,
        });
    }
    let manifest: LauncherInstalled = serde_json::from_slice(&bytes)?;
    if manifest.installation_list.len() > limits.max_installations {
        return Err(MetadataError::TooManyInstallations {
            actual: manifest.installation_list.len(),
            maximum: limits.max_installations,
        });
    }
    Ok(manifest)
}

fn deduplicate_paths(paths: Vec<PathBuf>) -> Vec<PathBuf> {
    let mut keyed = BTreeMap::new();
    for path in paths {
        let key = canonical_or_original(path.clone())
            .to_string_lossy()
            .to_ascii_lowercase();
        keyed.entry(key).or_insert(path);
    }
    keyed.into_values().collect()
}

fn canonical_or_original(path: PathBuf) -> PathBuf {
    std::fs::canonicalize(&path).unwrap_or(path)
}

fn warning(path: PathBuf, error: MetadataError) -> DiscoveryWarning {
    DiscoveryWarning {
        path,
        message: error.to_string(),
    }
}
