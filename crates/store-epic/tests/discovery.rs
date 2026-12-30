use moogle_domain::HostPlatform;
use moogle_product_catalog::KH_PRODUCTS;
use moogle_store_epic::{DiscoveryLimits, discover_epic, launch_address};
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};
use tempfile::TempDir;

fn epic_entry(product_index: usize, install_root: &Path, version: &str) -> Value {
    let product = &KH_PRODUCTS[product_index];
    json!({
        "InstallLocation": install_root,
        "NamespaceId": product.epic_namespace_id,
        "ItemId": format!("item-{product_index}"),
        "ArtifactId": format!("artifact-{product_index}"),
        "AppVersion": version,
        "AppName": format!("app-{product_index}")
    })
}

fn write_manifest(directory: &Path, name: &str, entries: Vec<Value>) -> PathBuf {
    let path = directory.join(name);
    let value = json!({ "InstallationList": entries });
    fs::write(
        &path,
        serde_json::to_vec_pretty(&value).expect("serialize fixture"),
    )
    .expect("write launcher fixture");
    path
}

#[test]
fn discovers_known_products_and_ignores_unrelated_entries() {
    let directory = TempDir::new().expect("create temp directory");
    let first = directory.path().join("KH_1_5_2_5");
    let third = directory.path().join("KH3");
    fs::create_dir_all(&first).expect("create first product");
    fs::create_dir_all(&third).expect("create third product");
    let unrelated = json!({
        "NamespaceId": "unrelated",
        "InstallLocation": "relative/untrusted"
    });
    let manifest = write_manifest(
        directory.path(),
        "LauncherInstalled.dat",
        vec![
            unrelated,
            epic_entry(2, &third, "1.2.3"),
            epic_entry(0, &first, "1.0.0.10_WW"),
        ],
    );

    let report = discover_epic(
        HostPlatform::Windows,
        std::slice::from_ref(&manifest),
        &[],
        &DiscoveryLimits::default(),
    );

    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    assert_eq!(report.searched_manifests, vec![manifest]);
    assert_eq!(report.installations.len(), 2);
    assert_eq!(report.installations[0].product.id, "kh-1.5-2.5");
    assert_eq!(report.installations[1].product.id, "kh3");
    assert_eq!(report.installations[1].app_version, "1.2.3");
    assert_eq!(report.installations[1].evidence.len(), 4);
}

#[test]
fn rejects_relative_or_missing_known_install_locations() {
    let directory = TempDir::new().expect("create temp directory");
    let mut relative = epic_entry(1, Path::new("relative/path"), "1.0");
    relative["InstallLocation"] = json!("../escape");
    let manifest = write_manifest(directory.path(), "relative.dat", vec![relative]);

    let report = discover_epic(
        HostPlatform::Windows,
        &[manifest],
        &[],
        &DiscoveryLimits::default(),
    );

    assert!(report.installations.is_empty());
    assert_eq!(report.warnings.len(), 1);
    assert!(report.warnings[0].message.contains("absolute path"));
}

#[test]
fn enforces_entry_and_file_limits_before_accepting_content() {
    let directory = TempDir::new().expect("create temp directory");
    let manifest = write_manifest(directory.path(), "limited.dat", vec![json!({}), json!({})]);
    let entry_limits = DiscoveryLimits {
        max_installations: 1,
        ..DiscoveryLimits::default()
    };
    let report = discover_epic(
        HostPlatform::Windows,
        std::slice::from_ref(&manifest),
        &[],
        &entry_limits,
    );
    assert!(report.installations.is_empty());
    assert!(report.warnings[0].message.contains("maximum is 1"));

    let byte_limits = DiscoveryLimits {
        max_manifest_bytes: 4,
        ..DiscoveryLimits::default()
    };
    let report = discover_epic(HostPlatform::Windows, &[manifest], &[], &byte_limits);
    assert!(report.installations.is_empty());
    assert!(report.warnings[0].message.contains("maximum is 4"));
}

#[test]
fn keeps_one_slot_across_duplicate_launcher_manifests() {
    let directory = TempDir::new().expect("create temp directory");
    let install_root = directory.path().join("KH_2_8");
    fs::create_dir_all(&install_root).expect("create product root");
    let first = write_manifest(
        directory.path(),
        "first.dat",
        vec![epic_entry(1, &install_root, "1")],
    );
    let second = write_manifest(
        directory.path(),
        "second.dat",
        vec![epic_entry(1, &install_root, "1")],
    );

    let report = discover_epic(
        HostPlatform::Windows,
        &[first, second],
        &[],
        &DiscoveryLimits::default(),
    );

    assert_eq!(report.installations.len(), 1);
    assert_eq!(report.installations[0].product.id, "kh-2.8");
    assert_eq!(report.warnings.len(), 1);
    assert!(
        report.warnings[0]
            .message
            .contains("duplicate Epic installation")
    );
}

#[test]
fn the_launcher_only_starts_the_folder_that_it_installed() {
    let directory = TempDir::new().expect("create temp directory");
    let (game, other) = (
        directory.path().join("KH_MoM"),
        directory.path().join("Copy"),
    );
    fs::create_dir_all(&game).expect("create game");
    fs::create_dir_all(&other).expect("create copy");
    let address = |app_name: &str, root: &Path| {
        let mut entry = epic_entry(3, &game, "1.0");
        entry["AppName"] = json!(app_name);
        let manifest = write_manifest(directory.path(), "launch.dat", vec![entry]);
        let limits = DiscoveryLimits::default();
        let report = discover_epic(HostPlatform::Windows, &[manifest], &[], &limits);
        assert_eq!(report.installations[0].product.id, "kh-mom");
        launch_address(&report, root)
    };
    assert_eq!(
        address("Melody", &game).as_deref(),
        Some(
            "com.epicgames.launcher://apps/3671db367c594e2ab5020105dc52dc65%3Aitem-3%3AMelody?action=launch&silent=true"
        )
    );
    assert_eq!(address("Melody", &other), None);
    for name in ["Melody?action=uninstall&x=", "../Melody", "a b"] {
        assert_eq!(address(name, &game), None, "{name}");
    }
}

/// The launcher of a bottle writes the paths of its own Windows.
#[test]
fn finds_the_collections_of_the_launcher_of_a_bottle() {
    let temp = TempDir::new().unwrap();
    let disk = temp.path().join("Bottles/Epic Games/drive_c");
    let game = disk.join("Program Files/Epic Games/KH_1.5_2.5");
    fs::create_dir_all(&game).unwrap();
    let bottle = moogle_crossover::Bottle::around(&game).unwrap();
    let list = moogle_store_epic::epic_list(&bottle);
    let folder = list.parent().unwrap();
    fs::create_dir_all(folder).unwrap();
    let written = Path::new(r"C:\Program Files\Epic Games\KH_1.5_2.5");
    write_manifest(
        folder,
        "LauncherInstalled.dat",
        vec![epic_entry(0, written, "1.0.0.10_WW")],
    );

    let limits = DiscoveryLimits::default();
    let report = discover_epic(HostPlatform::MacOs, &[list], &[], &limits);
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    let found = report.installations[0].root.canonicalize().unwrap();
    assert_eq!(found, game.canonicalize().unwrap());
}
