//! Looks for the collections in the folders of Steam.

use moogle_crossover::real_path;
use moogle_domain::HostPlatform;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::{Path, PathBuf};

use crate::catalog::steam_products;
use crate::manifest::{MetadataError, inspect_product, parse_library_folders};
use crate::report::{DiscoveryLimits, DiscoveryWarning, SteamDiscoveryReport};

/// Finds the collections. Each root can be the folder of Steam, a library or its `steamapps`.
/// It only looks in these folders and in the libraries that they name.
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
    while let Some(steamapps) = pending.pop_front() {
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
            .cmp(&right.product.steam_app_id)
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
            || steam_products()
                .any(|(_, app_id)| root.join(format!("appmanifest_{app_id}.acf")).is_file()))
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
                let written = Some(folder.path).filter(|path| path.len() <= 4096);
                let Some(library) = written.and_then(|path| real_path(&manifest_path, &path))
                else {
                    warnings.push(DiscoveryWarning {
                        path: manifest_path.clone(),
                        message: "Steam library path is not a bounded absolute path".to_owned(),
                    });
                    continue;
                };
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
    for (product, app_id) in steam_products() {
        let manifest_path = steamapps.join(format!("appmanifest_{app_id}.acf"));
        if !manifest_path.is_file() {
            continue;
        }
        match inspect_product(
            host,
            steamapps,
            &manifest_path,
            (product, app_id),
            limits.max_app_manifest_bytes,
        ) {
            Ok(installation) => {
                let root_key = canonical_or_original(installation.root.clone());
                if let Some(previous) = seen.get(app_id) {
                    report.warnings.push(DiscoveryWarning {
                        path: installation.root,
                        message: format!(
                            "duplicate Steam installation for app {app_id}; using {}",
                            previous.display()
                        ),
                    });
                } else {
                    seen.insert(app_id, root_key);
                    report.installations.push(installation);
                }
            }
            Err(error) => report.warnings.push(warning(manifest_path, error)),
        }
    }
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
