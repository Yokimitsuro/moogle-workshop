//! Reads the file where the Epic launcher keeps its games.

use moogle_domain::{DetectionEvidence, HostPlatform};
use moogle_product_catalog::KhProduct;
use serde::Deserialize;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use thiserror::Error;

use crate::report::{DiscoveryLimits, EpicProductInstallation};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub(crate) struct LauncherInstalled {
    pub(crate) installation_list: Vec<LauncherEntry>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub(crate) struct LauncherEntry {
    #[serde(default)]
    install_location: String,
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

pub(crate) fn read_manifest(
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

pub(crate) fn inspect_entry(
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
        item_id: entry.item_id,
        app_name: entry.app_name,
        artifact_id: entry.artifact_id,
        evidence,
    })
}
