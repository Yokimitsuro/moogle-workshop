use crate::{KH_STEAM_PRODUCTS, SteamProduct};
use moogle_domain::{DetectionEvidence, HostPlatform, InstallPath};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use thiserror::Error;

/// Resource limits for read-only Steam metadata discovery.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiscoveryLimits {
    /// Maximum number of Steam libraries reached from explicit search roots.
    pub max_libraries: usize,
    /// Maximum size of `libraryfolders.vdf`.
    pub max_library_manifest_bytes: u64,
    /// Maximum size of one `appmanifest_*.acf`.
    pub max_app_manifest_bytes: u64,
}

impl Default for DiscoveryLimits {
    fn default() -> Self {
        Self {
            max_libraries: 128,
            max_library_manifest_bytes: 4 * 1024 * 1024,
            max_app_manifest_bytes: 1024 * 1024,
        }
    }
}

/// A non-fatal problem encountered while inspecting an explicitly allowed root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveryWarning {
    /// File or directory associated with the warning.
    pub path: PathBuf,
    /// User-facing explanation.
    pub message: String,
}

/// A Steam product identified by its own manifest and existing install directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SteamProductInstallation {
    /// Known product catalog entry.
    pub product: &'static SteamProduct,
    /// Host on which the Steam library was inspected.
    pub host: HostPlatform,
    /// Product root below `steamapps/common`.
    pub root: PathBuf,
    /// Steam build identifier from the app manifest.
    pub build_id: String,
    /// Steam state flags, retained as evidence without interpreting undocumented bits.
    pub state_flags: Option<String>,
    /// Positive evidence that identified the product.
    pub evidence: Vec<DetectionEvidence>,
}

/// Complete read-only result. One malformed library does not hide valid siblings.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SteamDiscoveryReport {
    /// Steam library metadata directories that were actually inspected.
    pub searched_steamapps: Vec<PathBuf>,
    /// Products positively identified from known Steam application manifests.
    pub installations: Vec<SteamProductInstallation>,
    /// Non-fatal metadata or limit failures.
    pub warnings: Vec<DiscoveryWarning>,
}

#[derive(Debug, Deserialize)]
struct LibraryFolder {
    path: String,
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

/// Discovers known KH products without recursively scanning outside supplied roots.
///
/// Each root may be a Steam root, a Steam library root, or its `steamapps`
/// directory. Additional libraries are followed only through bounded
/// `libraryfolders.vdf` entries.
#[must_use]
pub fn discover_steam(
    host: HostPlatform,
    search_roots: &[PathBuf],
    limits: &DiscoveryLimits,
) -> SteamDiscoveryReport {
    let mut report = SteamDiscoveryReport::default();
    let mut pending = VecDeque::new();
    for root in search_roots {
        add_root_candidates(root, &mut pending);
    }

    let mut seen_libraries = BTreeSet::new();
    let mut seen_installations = BTreeMap::new();
    while let Some(candidate) = pending.pop_front() {
        let steamapps = candidate;
        let library_key = canonical_or_original(steamapps.clone());
        if !seen_libraries.insert(library_key) {
            continue;
        }
        if seen_libraries.len() > limits.max_libraries {
            report.warnings.push(DiscoveryWarning {
                path: steamapps,
                message: format!(
                    "Steam library limit exceeded; maximum is {}",
                    limits.max_libraries
                ),
            });
            break;
        }
        report.searched_steamapps.push(steamapps.clone());

        enqueue_linked_libraries(&steamapps, limits, &mut pending, &mut report.warnings);
        inspect_known_products(
            &host,
            &steamapps,
            limits,
            &mut seen_installations,
            &mut report,
        );
    }

    report.installations.sort_by(|left, right| {
        left.product
            .steam_app_id
            .cmp(right.product.steam_app_id)
            .then_with(|| left.root.cmp(&right.root))
    });
    report.searched_steamapps.sort();
    report.warnings.sort_by(|left, right| {
        left.path
            .cmp(&right.path)
            .then(left.message.cmp(&right.message))
    });
    report
}

fn add_root_candidates(root: &Path, pending: &mut VecDeque<PathBuf>) {
    let nested = root.join("steamapps");
    if nested.is_dir() {
        pending.push_back(nested);
    }
    if root.is_dir()
        && (root.join("libraryfolders.vdf").is_file()
            || KH_STEAM_PRODUCTS.iter().any(|product| {
                root.join(format!("appmanifest_{}.acf", product.steam_app_id))
                    .is_file()
            }))
    {
        pending.push_back(root.to_path_buf());
    }
}

fn enqueue_linked_libraries(
    steamapps: &Path,
    limits: &DiscoveryLimits,
    pending: &mut VecDeque<PathBuf>,
    warnings: &mut Vec<DiscoveryWarning>,
) {
    let manifest_path = steamapps.join("libraryfolders.vdf");
    if !manifest_path.is_file() {
        return;
    }
    match parse_library_folders(&manifest_path, limits.max_library_manifest_bytes) {
        Ok(folders) => {
            for folder in folders.into_values() {
                let library = PathBuf::from(&folder.path);
                if folder.path.len() > 4096 || !library.is_absolute() {
                    warnings.push(DiscoveryWarning {
                        path: manifest_path.clone(),
                        message: "Steam library path is not a bounded absolute path".to_owned(),
                    });
                    continue;
                }
                let candidate = library.join("steamapps");
                if candidate.is_dir() {
                    pending.push_back(candidate);
                }
            }
        }
        Err(error) => warnings.push(warning(manifest_path, error)),
    }
}

fn inspect_known_products(
    host: &HostPlatform,
    steamapps: &Path,
    limits: &DiscoveryLimits,
    seen: &mut BTreeMap<&'static str, PathBuf>,
    report: &mut SteamDiscoveryReport,
) {
    for product in KH_STEAM_PRODUCTS {
        let manifest_path = steamapps.join(format!("appmanifest_{}.acf", product.steam_app_id));
        if !manifest_path.is_file() {
            continue;
        }
        match inspect_product(
            host,
            steamapps,
            &manifest_path,
            product,
            limits.max_app_manifest_bytes,
        ) {
            Ok(installation) => {
                let root_key = canonical_or_original(installation.root.clone());
                if let Some(previous) = seen.get(product.steam_app_id) {
                    report.warnings.push(DiscoveryWarning {
                        path: installation.root,
                        message: format!(
                            "duplicate Steam installation for app {}; using {}",
                            product.steam_app_id,
                            previous.display()
                        ),
                    });
                } else {
                    seen.insert(product.steam_app_id, root_key);
                    report.installations.push(installation);
                }
            }
            Err(error) => report.warnings.push(warning(manifest_path, error)),
        }
    }
}

pub(crate) fn inspect_product(
    host: &HostPlatform,
    steamapps: &Path,
    manifest_path: &Path,
    product: &'static SteamProduct,
    max_bytes: u64,
) -> Result<SteamProductInstallation, MetadataError> {
    let text = read_limited_utf8(manifest_path, max_bytes)?;
    let (manifest, _root_key) = keyvalues_serde::from_str_with_key::<AppState>(&text)?;
    if manifest.appid != product.steam_app_id {
        return Err(MetadataError::WrongAppId {
            actual: manifest.appid,
            expected: product.steam_app_id,
        });
    }
    if manifest.buildid.is_empty()
        || manifest.buildid.len() > 64
        || !manifest.buildid.bytes().all(|byte| byte.is_ascii_digit())
    {
        return Err(MetadataError::InvalidBuildId);
    }
    if manifest
        .state_flags
        .as_ref()
        .is_some_and(|flags| flags.len() > 32 || !flags.bytes().all(|byte| byte.is_ascii_digit()))
    {
        return Err(MetadataError::InvalidStateFlags);
    }
    if manifest.installdir.is_empty() || manifest.installdir.len() > 1024 {
        return Err(MetadataError::InvalidInstallDirectoryLength);
    }

    let relative = InstallPath::new(PathBuf::from(&manifest.installdir))
        .map_err(|_| MetadataError::UnsafeInstallDirectory)?;
    let install_root = steamapps.join("common").join(relative.as_path());
    if !install_root.is_dir() {
        return Err(MetadataError::MissingInstallDirectory);
    }
    let mut evidence = vec![
        DetectionEvidence {
            kind: "steam.app-id".to_owned(),
            path: manifest_path.to_path_buf(),
            observed: product.steam_app_id.to_owned(),
        },
        DetectionEvidence {
            kind: "steam.build-id".to_owned(),
            path: manifest_path.to_path_buf(),
            observed: manifest.buildid.clone(),
        },
        DetectionEvidence {
            kind: "steam.install-directory".to_owned(),
            path: install_root.clone(),
            observed: manifest.installdir,
        },
    ];
    if let Some(name) = manifest
        .name
        .filter(|name| !name.trim().is_empty() && name.len() <= 512)
    {
        evidence.push(DetectionEvidence {
            kind: "steam.product-name".to_owned(),
            path: manifest_path.to_path_buf(),
            observed: name,
        });
    }

    Ok(SteamProductInstallation {
        product,
        host: host.clone(),
        root: install_root,
        build_id: manifest.buildid,
        state_flags: manifest.state_flags,
        evidence,
    })
}

fn parse_library_folders(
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

fn canonical_or_original(path: PathBuf) -> PathBuf {
    std::fs::canonicalize(&path).unwrap_or(path)
}

fn warning(path: PathBuf, error: MetadataError) -> DiscoveryWarning {
    DiscoveryWarning {
        path,
        message: error.to_string(),
    }
}
