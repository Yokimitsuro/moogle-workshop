//! Looks for the collections in the lists of the Epic launcher and of Heroic.

use moogle_crossover::Bottle;
use moogle_domain::HostPlatform;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::heroic::{find_in_heroic, heroic_folders};
use crate::manifest::{LauncherEntry, MetadataError, inspect_entry, product_of, read_manifest};
use crate::report::{
    DiscoveryLimits, DiscoveryWarning, EpicDiscoveryReport, EpicProductInstallation,
};

const LIST: &str = "Epic/UnrealEngineLauncher/LauncherInstalled.dat";

/// Where the launcher keeps its list of games. It is a program for Windows, so on a Mac it can
/// be in the bottles of CrossOver.
#[must_use]
pub fn system_epic_manifests(host: &HostPlatform) -> Vec<PathBuf> {
    if matches!(host, HostPlatform::Windows) {
        let data = std::env::var_os("ProgramData").map(PathBuf::from);
        return data.into_iter().map(|data| data.join(LIST)).collect();
    }
    Bottle::all(host).iter().map(epic_list).collect()
}

/// The list of the launcher that is in a bottle.
#[must_use]
pub fn epic_list(bottle: &Bottle) -> PathBuf {
    bottle.disk().join("ProgramData").join(LIST)
}

/// Finds the collections in the lists of this computer, and in other ones.
#[must_use]
pub fn discover_epic_auto(
    host: HostPlatform,
    additional_manifests: &[PathBuf],
    limits: &DiscoveryLimits,
) -> EpicDiscoveryReport {
    let mut paths = system_epic_manifests(&host);
    paths.extend(additional_manifests.iter().cloned());
    let heroic = heroic_folders(&host);
    discover_epic(host, &paths, &heroic, limits)
}

/// Finds the collections, only in these lists of the launcher and folders of Heroic.
#[must_use]
pub fn discover_epic(
    host: HostPlatform,
    manifest_paths: &[PathBuf],
    heroic: &[PathBuf],
    limits: &DiscoveryLimits,
) -> EpicDiscoveryReport {
    let mut report = EpicDiscoveryReport::default();
    let mut found = Found::default();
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
                    &mut found,
                    &mut report,
                );
            }
            Err(error) => report.warnings.push(warning(manifest_path, error)),
        }
    }
    for folder in heroic {
        find_in_heroic(folder, &host, limits, &mut found, &mut report);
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
    found: &mut Found,
    report: &mut EpicDiscoveryReport,
) {
    for entry in entries {
        let product = product_of(manifest_path, &entry.namespace_id, &entry.install_location);
        let Some(product) = product else {
            continue;
        };
        let inspected = inspect_entry(host, manifest_path, product, entry);
        found.add(inspected, manifest_path, report);
    }
}

/// The collections found until now. The first one of each product stays.
#[derive(Default)]
pub(crate) struct Found(BTreeMap<&'static str, PathBuf>);

impl Found {
    pub(crate) fn add(
        &mut self,
        inspected: Result<EpicProductInstallation, MetadataError>,
        list: &Path,
        report: &mut EpicDiscoveryReport,
    ) {
        let installation = match inspected {
            Ok(installation) => installation,
            Err(error) => {
                report.warnings.push(warning(list.to_path_buf(), error));
                return;
            }
        };
        let product = installation.product.id;
        if let Some(previous) = self.0.get(product) {
            report.warnings.push(DiscoveryWarning {
                path: installation.root,
                message: format!(
                    "duplicate Epic installation for {product}; using {}",
                    previous.display()
                ),
            });
        } else {
            self.0
                .insert(product, canonical_or_original(installation.root.clone()));
            report.installations.push(installation);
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

pub(crate) fn canonical_or_original(path: PathBuf) -> PathBuf {
    std::fs::canonicalize(&path).unwrap_or(path)
}

pub(crate) fn warning(path: PathBuf, error: MetadataError) -> DiscoveryWarning {
    DiscoveryWarning {
        path,
        message: error.to_string(),
    }
}
