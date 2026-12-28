//! Looks for the collections in the lists of the Epic launcher.

use moogle_domain::HostPlatform;
use moogle_product_catalog::product_by_epic_namespace;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::manifest::{LauncherEntry, MetadataError, inspect_entry, read_manifest};
use crate::report::{DiscoveryLimits, DiscoveryWarning, EpicDiscoveryReport};

/// Where the launcher keeps its list of games. It only exists for Windows.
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

/// Finds the collections in the list of the launcher, and in other lists.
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

/// Finds the collections, only in these lists.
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
