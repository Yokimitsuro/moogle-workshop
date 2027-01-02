//! Reads the files where the Epic launcher keeps its games.

use moogle_crossover::real_path;
use moogle_domain::{DetectionEvidence, HostPlatform};
use moogle_installation_pc::validate_product_root;
use moogle_product_catalog::{KH_PRODUCTS, KhProduct, product_by_epic_namespace};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use std::fs::File;
use std::io::Read;
use std::path::Path;
use thiserror::Error;

use crate::journal;
use crate::report::{DiscoveryLimits, EpicProductInstallation};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct LauncherInstalled {
    installation_list: Vec<LauncherEntry>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub(crate) struct LauncherEntry {
    #[serde(default)]
    pub(crate) install_location: String,
    #[serde(default)]
    pub(crate) namespace_id: String,
    #[serde(default)]
    item_id: String,
    #[serde(default)]
    artifact_id: String,
    #[serde(default)]
    app_version: String,
    #[serde(default)]
    app_name: String,
}

impl LauncherEntry {
    /// A game of another list. Epic says its version and its names in the same way.
    pub(crate) fn new(
        install_location: String,
        namespace_id: String,
        item_id: String,
        app_name: String,
        app_version: String,
    ) -> Self {
        Self {
            install_location,
            namespace_id,
            item_id,
            artifact_id: app_name.clone(),
            app_version,
            app_name,
        }
    }
}

#[derive(Debug, Error)]
pub(crate) enum MetadataError {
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

/// Reads the list of the old launcher, or the one of the new one.
pub(crate) fn read_manifest(
    path: &Path,
    limits: &DiscoveryLimits,
) -> Result<Vec<LauncherEntry>, MetadataError> {
    if path.file_name().is_some_and(|name| name == journal::NAME) {
        return journal::read_journal(path, limits);
    }
    let manifest: LauncherInstalled = read_json(path, limits.max_manifest_bytes)?;
    if manifest.installation_list.len() > limits.max_installations {
        return Err(MetadataError::TooManyInstallations {
            actual: manifest.installation_list.len(),
            maximum: limits.max_installations,
        });
    }
    Ok(manifest.installation_list)
}

/// Reads a file that is not longer than `maximum`.
pub(crate) fn read_json<T: DeserializeOwned>(
    path: &Path,
    maximum: u64,
) -> Result<T, MetadataError> {
    Ok(serde_json::from_slice(&read_bytes(path, maximum)?)?)
}

pub(crate) fn read_bytes(path: &Path, maximum: u64) -> Result<Vec<u8>, MetadataError> {
    let length = std::fs::metadata(path)?.len();
    if length > maximum {
        return Err(MetadataError::TooLarge {
            actual: length,
            maximum,
        });
    }
    let mut bytes = Vec::with_capacity(usize::try_from(length).unwrap_or(0));
    File::open(path)?
        .take(maximum.saturating_add(1))
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > maximum {
        return Err(MetadataError::TooLarge {
            actual: bytes.len() as u64,
            maximum,
        });
    }
    Ok(bytes)
}

/// The collection of a game of a list. The shop can have another number for the version of a country,
/// so its programs also say it. `folder` is as it is in the list.
pub(crate) fn product_of(
    list: &Path,
    namespace_id: &str,
    folder: &str,
) -> Option<&'static KhProduct> {
    product_by_epic_namespace(namespace_id).or_else(|| {
        let root = real_path(list, folder)?;
        let name = root.file_name()?.to_str()?.to_ascii_lowercase();
        // Nobody wants to wait for all the other games.
        if !name.starts_with("kh") && !name.starts_with("kingdom") {
            return None;
        }
        let mut products = KH_PRODUCTS.iter();
        products.find(|product| {
            let report = validate_product_root(product.id, &root);
            product.epic_namespace_id.is_some() && report.is_ok_and(|report| report.is_valid())
        })
    })
}

pub(crate) fn inspect_entry(
    host: &HostPlatform,
    manifest_path: &Path,
    product: &'static KhProduct,
    entry: LauncherEntry,
) -> Result<EpicProductInstallation, MetadataError> {
    if entry.install_location.is_empty() || entry.install_location.len() > 4096 {
        return Err(MetadataError::UnsafeInstallLocation);
    }
    let root = real_path(manifest_path, &entry.install_location)
        .ok_or(MetadataError::UnsafeInstallLocation)?;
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

    let evidence = |kind: &str, path: &Path, observed: &str| DetectionEvidence {
        kind: kind.to_owned(),
        path: path.to_path_buf(),
        observed: observed.to_owned(),
    };
    let evidence = vec![
        evidence("epic.namespace-id", manifest_path, &entry.namespace_id),
        evidence("epic.item-id", manifest_path, &entry.item_id),
        evidence("epic.app-version", manifest_path, &entry.app_version),
        evidence("epic.install-location", &root, &entry.install_location),
    ];

    Ok(EpicProductInstallation {
        product,
        host: host.clone(),
        root,
        app_version: entry.app_version,
        namespace_id: entry.namespace_id,
        item_id: entry.item_id,
        app_name: entry.app_name,
        artifact_id: entry.artifact_id,
        heroic: None,
        evidence,
    })
}
