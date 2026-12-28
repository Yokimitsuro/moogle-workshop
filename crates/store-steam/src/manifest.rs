//! Reads the files where Steam keeps its folders and games.

use moogle_domain::{DetectionEvidence, HostPlatform, InstallPath};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use thiserror::Error;

use crate::SteamProduct;
use crate::report::{DiscoveryLimits, SteamProductInstallation};

#[derive(Debug, Deserialize)]
pub(crate) struct LibraryFolder {
    pub(crate) path: String,
}

#[derive(Debug, Deserialize)]
struct AppState {
    appid: String,
    installdir: String,
    buildid: String,
    #[serde(rename = "StateFlags", default)]
    state_flags: Option<String>,
    #[serde(default)]
    name: Option<String>,
}

#[derive(Debug, Error)]
pub(crate) enum MetadataError {
    #[error("cannot read metadata: {0}")]
    Io(#[from] std::io::Error),
    #[error("file is {actual} bytes; maximum is {maximum}")]
    TooLarge { actual: u64, maximum: u64 },
    #[error("metadata is not valid UTF-8: {0}")]
    Utf8(#[from] std::string::FromUtf8Error),
    #[error("metadata is not valid Valve KeyValues: {0}")]
    Vdf(#[source] Box<keyvalues_serde::Error>),
    #[error("manifest app ID is '{actual}', expected '{expected}'")]
    WrongAppId {
        actual: String,
        expected: &'static str,
    },
    #[error("install directory is not a safe relative path")]
    UnsafeInstallDirectory,
    #[error("install directory is empty or exceeds 1024 bytes")]
    InvalidInstallDirectoryLength,
    #[error("install directory does not exist")]
    MissingInstallDirectory,
    #[error("Steam build ID is empty, too long, or not numeric")]
    InvalidBuildId,
    #[error("Steam state flags are too long or not numeric")]
    InvalidStateFlags,
}

impl From<keyvalues_serde::Error> for MetadataError {
    fn from(error: keyvalues_serde::Error) -> Self {
        Self::Vdf(Box::new(error))
    }
}

impl AppState {
    fn check(&self) -> Result<(), MetadataError> {
        let is_number = |text: &str, limit: usize| {
            text.len() <= limit && text.bytes().all(|byte| byte.is_ascii_digit())
        };
        if self.buildid.is_empty() || !is_number(&self.buildid, 64) {
            return Err(MetadataError::InvalidBuildId);
        }
        if self
            .state_flags
            .as_ref()
            .is_some_and(|flags| !is_number(flags, 32))
        {
            return Err(MetadataError::InvalidStateFlags);
        }
        if self.installdir.is_empty() || self.installdir.len() > 1024 {
            return Err(MetadataError::InvalidInstallDirectoryLength);
        }
        Ok(())
    }
}

pub(crate) fn inspect_product(
    host: &HostPlatform,
    steamapps: &Path,
    manifest_path: &Path,
    (product, app_id): (&'static SteamProduct, &'static str),
    max_bytes: u64,
) -> Result<SteamProductInstallation, MetadataError> {
    let text = read_limited_utf8(manifest_path, max_bytes)?;
    let (manifest, _root_key) = keyvalues_serde::from_str_with_key::<AppState>(&text)?;
    if manifest.appid != app_id {
        return Err(MetadataError::WrongAppId {
            actual: manifest.appid,
            expected: app_id,
        });
    }
    manifest.check()?;
    let relative = InstallPath::new(PathBuf::from(&manifest.installdir))
        .map_err(|_| MetadataError::UnsafeInstallDirectory)?;
    let install_root = steamapps.join("common").join(relative.as_path());
    if !install_root.is_dir() {
        return Err(MetadataError::MissingInstallDirectory);
    }
    let evidence = |kind: &str, path: &Path, observed: &str| DetectionEvidence {
        kind: kind.to_owned(),
        path: path.to_path_buf(),
        observed: observed.to_owned(),
    };
    let mut found = vec![
        evidence("steam.app-id", manifest_path, app_id),
        evidence("steam.build-id", manifest_path, &manifest.buildid),
        evidence(
            "steam.install-directory",
            &install_root,
            &manifest.installdir,
        ),
    ];
    if let Some(name) = manifest
        .name
        .filter(|name| !name.trim().is_empty() && name.len() <= 512)
    {
        found.push(evidence("steam.product-name", manifest_path, &name));
    }

    Ok(SteamProductInstallation {
        product,
        host: host.clone(),
        root: install_root,
        build_id: manifest.buildid,
        state_flags: manifest.state_flags,
        evidence: found,
    })
}

/// Folder of a tool of Steam, such as Proton, if this library has it.
pub(crate) fn install_folder(steamapps: &Path, app_id: &str) -> Option<PathBuf> {
    let manifest = steamapps.join(format!("appmanifest_{app_id}.acf"));
    let limit = DiscoveryLimits::default().max_app_manifest_bytes;
    let text = read_limited_utf8(&manifest, limit).ok()?;
    let (state, _) = keyvalues_serde::from_str_with_key::<AppState>(&text).ok()?;
    state.check().ok()?;
    let relative = InstallPath::new(PathBuf::from(&state.installdir)).ok()?;
    let folder = steamapps.join("common").join(relative.as_path());
    (state.appid == app_id && folder.is_dir()).then_some(folder)
}

pub(crate) fn parse_library_folders(
    path: &Path,
    max_bytes: u64,
) -> Result<BTreeMap<String, LibraryFolder>, MetadataError> {
    let text = read_limited_utf8(path, max_bytes)?;
    let (folders, _root_key) =
        keyvalues_serde::from_str_with_key::<BTreeMap<String, LibraryFolder>>(&text)?;
    Ok(folders)
}

pub(crate) fn read_limited_utf8(path: &Path, maximum: u64) -> Result<String, MetadataError> {
    let metadata = std::fs::metadata(path)?;
    if metadata.len() > maximum {
        return Err(MetadataError::TooLarge {
            actual: metadata.len(),
            maximum,
        });
    }
    let mut bytes = Vec::with_capacity(usize::try_from(metadata.len()).unwrap_or(0));
    File::open(path)?
        .take(maximum.saturating_add(1))
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > maximum {
        return Err(MetadataError::TooLarge {
            actual: bytes.len() as u64,
            maximum,
        });
    }
    Ok(String::from_utf8(bytes)?)
}
