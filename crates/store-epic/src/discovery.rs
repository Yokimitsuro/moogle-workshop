//! Looks for the collections in the lists of the Epic launcher and of Heroic.

use moogle_crossover::Bottle;
use moogle_domain::HostPlatform;
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

use crate::heroic::{find_in_heroic, heroic_folders};
use crate::journal;
use crate::manifest::{LauncherEntry, MetadataError, inspect_entry, product_of, read_manifest};
use crate::report::{
    DiscoveryLimits, DiscoveryWarning, EpicDiscoveryReport, EpicProductInstallation,
};

/// The list of the old launcher, in the data of all the users.
const OLD_LIST: &str = "Epic/UnrealEngineLauncher/LauncherInstalled.dat";
/// The folder of the new one, in the data of each user.
const NEW_LAUNCHER: &str = "com.epicgames.eglv2";

fn new_list(local_data: &Path) -> PathBuf {
    local_data.join(NEW_LAUNCHER).join(journal::NAME)
}

/// Where the launcher keeps its list of games: first the new launcher, and then the old one. It is
/// a program for Windows, so on a Mac it can be in the bottles of CrossOver.
#[must_use]
pub fn system_epic_manifests(host: &HostPlatform) -> Vec<PathBuf> {
    if matches!(host, HostPlatform::Windows) {
        let new = dirs::data_local_dir().map(|data| new_list(&data));
        let old = std::env::var_os("ProgramData").map(|data| Path::new(&data).join(OLD_LIST));
        return new.into_iter().chain(old).collect();
    }
    Bottle::all(host).iter().flat_map(epic_lists).collect()
}

/// The lists of the launchers that are in a bottle.
#[must_use]
pub fn epic_lists(bottle: &Bottle) -> Vec<PathBuf> {
    let disk = bottle.disk();
    let people = std::fs::read_dir(disk.join("users")).into_iter().flatten();
    let mut lists = people
        .filter_map(|person| Some(new_list(&person.ok()?.path().join("AppData/Local"))))
        .filter(|list| list.is_file())
        .collect::<Vec<_>>();
    lists.sort();
    lists.push(disk.join("ProgramData").join(OLD_LIST));
    lists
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
            Ok(entries) => {
                report.searched_manifests.push(manifest_path.clone());
                inspect_entries(&host, &manifest_path, entries, &mut found, &mut report);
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
        let root = canonical_or_original(installation.root.clone());
        if let Some(previous) = self.0.get(product) {
            // Both launchers can have the same one.
            if *previous == root {
                return;
            }
            report.warnings.push(DiscoveryWarning {
                path: installation.root,
                message: format!(
                    "duplicate Epic installation for {product}; using {}",
                    previous.display()
                ),
            });
        } else {
            self.0.insert(product, root);
            report.installations.push(installation);
        }
    }
}

/// Without the repeated ones, in the same order.
fn deduplicate_paths(mut paths: Vec<PathBuf>) -> Vec<PathBuf> {
    let mut seen = HashSet::new();
    paths.retain(|path| {
        let path = canonical_or_original(path.clone());
        seen.insert(path.to_string_lossy().to_ascii_lowercase())
    });
    paths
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
