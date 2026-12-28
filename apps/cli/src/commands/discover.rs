//! Finds the collections on this computer and checks their folders.

use moogle_domain::HostPlatform;
use moogle_installation_pc::{CandidateState, ValidationReport, validate_product_root};
use moogle_product_catalog::KH_PRODUCTS;
use moogle_store_epic::{DiscoveryLimits as EpicLimits, discover_epic_auto};
use moogle_store_steam::{DiscoveryLimits as SteamLimits, discover_steam_auto, steam_products};
use std::path::{Path, PathBuf};

use crate::Result;
use crate::output::display_path;

pub fn all(steam_roots: &[PathBuf], epic_manifests: &[PathBuf]) {
    let steam = discover_steam_auto(host(), steam_roots, &SteamLimits::default());
    let epic = discover_epic_auto(host(), epic_manifests, &EpicLimits::default());
    let found = KH_PRODUCTS.iter().map(|product| {
        let mut in_steam = steam.installations.iter();
        let mut in_epic = epic.installations.iter();
        (
            product,
            in_steam.find(|installation| installation.product.id == product.id),
            in_epic.find(|installation| installation.product.id == product.id),
        )
    });
    let found = found.collect::<Vec<_>>();
    let count = found
        .iter()
        .filter(|(_, steam, epic)| steam.is_some() || epic.is_some())
        .count();
    println!("Installations: {count}/{}", KH_PRODUCTS.len());
    for (product, steam, epic) in found {
        println!("{}", product.display_name);
        if let Some(installation) = steam {
            let root = display_path(&installation.root);
            println!("  [Steam] build {} — {root}", installation.build_id);
            print_discovered(product.id, &installation.root);
        }
        if let Some(installation) = epic {
            let root = display_path(&installation.root);
            println!("  [Epic] version {} — {root}", installation.app_version);
            print_discovered(product.id, &installation.root);
        }
        if steam.is_none() && epic.is_none() {
            println!("  [not found]");
        }
    }
    for warning in &steam.warnings {
        let path = warning.path.display();
        eprintln!("warning [Steam]: {path}: {}", warning.message);
    }
    for warning in &epic.warnings {
        let path = warning.path.display();
        eprintln!("warning [Epic]: {path}: {}", warning.message);
    }
}

pub fn steam(roots: &[PathBuf]) {
    let report = discover_steam_auto(host(), roots, &SteamLimits::default());
    if report.installations.is_empty() {
        println!("No known Kingdom Hearts Steam products found");
        if report.searched_steamapps.is_empty() {
            println!("No Steam library metadata found; use --root to add a location");
        }
    }
    let (count, total) = (report.installations.len(), steam_products().count());
    println!("Installations: {count}/{total}");
    for (product, app) in steam_products() {
        let name = product.display_name;
        let mut installations = report.installations.iter();
        let found = installations.find(|installation| installation.product == product);
        let Some(installation) = found else {
            println!("[not found] {name} [{app}]");
            continue;
        };
        println!("[installed] {name} [{app}] build {}", installation.build_id);
        println!("  Root: {}", display_path(&installation.root));
        println!("  Games: {}", product.games.join(", "));
    }
    for warning in &report.warnings {
        eprintln!("warning: {}: {}", warning.path.display(), warning.message);
    }
}

pub fn validate(product: &str, root: &Path) -> Result<()> {
    let report = validate_product_root(product, root)?;
    let root = display_path(&report.root);
    println!("Product: {}", report.product.display_name);
    println!("Root: {root}");
    print_validation(&report, "");
    if !report.is_valid() {
        let id = report.product.id;
        return Err(format!("{root} is not a validated {id} installation").into());
    }
    Ok(())
}

fn print_discovered(product_id: &str, root: &Path) {
    match validate_product_root(product_id, root) {
        Ok(report) => print_validation(&report, "    "),
        Err(error) => println!("    [metadata only] executable check failed: {error}"),
    }
}

fn print_validation(report: &ValidationReport, indent: &str) {
    if let Some(candidate) = report.matched() {
        println!("{indent}[validated] {}", display_path(&candidate.path));
        return;
    }
    println!("{indent}[not validated] no accepted collection executable");
    for candidate in &report.candidates {
        let path = candidate.relative_path.as_path().display();
        match &candidate.state {
            CandidateState::Missing => println!("{indent}  missing: {path}"),
            CandidateState::Rejected(reason) => println!("{indent}  rejected: {path} ({reason})"),
            CandidateState::Matched(_) => {}
        }
    }
}

fn host() -> HostPlatform {
    if cfg!(target_os = "windows") {
        HostPlatform::Windows
    } else if cfg!(target_os = "linux") {
        HostPlatform::Linux
    } else if cfg!(target_os = "macos") {
        HostPlatform::MacOs
    } else {
        HostPlatform::Other(std::env::consts::OS.to_owned())
    }
}
