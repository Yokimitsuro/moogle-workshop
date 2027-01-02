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

/// The start of a program of 64 bits for Windows.
fn program_for_windows() -> Vec<u8> {
    const START: usize = 0x80;
    let mut bytes = vec![0; 0x200];
    let mut put = |at: usize, part: &[u8]| bytes[at..at + part.len()].copy_from_slice(part);
    put(0, b"MZ");
    put(0x3C, &(START as u32).to_le_bytes());
    put(START, b"PE\0\0\x64\x86\x07\0");
    put(START + 20, &[0xF0, 0, 0x22, 0, 0x0B, 0x02]);
    bytes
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
    let other_root = directory.path().join("Older copy");
    fs::create_dir_all(&install_root).expect("create product root");
    fs::create_dir_all(&other_root).expect("create the other product root");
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

    let third = write_manifest(
        directory.path(),
        "a third.dat",
        vec![epic_entry(1, &other_root, "1")],
    );

    let limits = DiscoveryLimits::default();
    let same = discover_epic(
        HostPlatform::Windows,
        &[first.clone(), second],
        &[],
        &limits,
    );
    assert_eq!(same.installations.len(), 1);
    assert!(same.warnings.is_empty(), "{:?}", same.warnings);

    let report = discover_epic(HostPlatform::Windows, &[first, third], &[], &limits);
    assert_eq!(report.installations.len(), 1);
    assert_eq!(report.installations[0].product.id, "kh-2.8");
    assert_eq!(report.installations[0].root, install_root);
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

#[test]
fn the_version_of_another_country_is_recognized_by_its_programs() {
    let directory = TempDir::new().unwrap();
    let japan = directory.path().join("KH_2.8_JP");
    let other = directory.path().join("Another game");
    for folder in [&japan, &other] {
        fs::create_dir_all(folder).unwrap();
        for program in moogle_installation_pc::probe_by_product_id("kh-2.8")
            .unwrap()
            .executable_candidates
        {
            let program = folder.join(program);
            fs::create_dir_all(program.parent().unwrap()).unwrap();
            fs::write(program, program_for_windows()).unwrap();
        }
    }
    let entry = |folder: &Path| {
        let mut entry = epic_entry(1, folder, "1.0.0.10_JP");
        entry["NamespaceId"] = json!("another-number");
        entry
    };
    let limits = DiscoveryLimits::default();
    let list = write_manifest(
        directory.path(),
        "japan.dat",
        vec![entry(&other), entry(&japan)],
    );
    let report = discover_epic(HostPlatform::Windows, &[list], &[], &limits);
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    assert_eq!(report.installations.len(), 1);
    assert_eq!(report.installations[0].product.id, "kh-2.8");
    let address = launch_address(&report, &japan).unwrap();
    assert!(
        address.contains("apps/another-number%3Aitem-1"),
        "{address}"
    );
}

/// The launcher of a bottle writes the paths of its own Windows.
#[test]
fn finds_the_collections_of_the_launcher_of_a_bottle() {
    let temp = TempDir::new().unwrap();
    let disk = temp.path().join("Bottles/Epic Games/drive_c");
    let game = disk.join("Program Files/Epic Games/KH_1.5_2.5");
    fs::create_dir_all(&game).unwrap();
    let bottle = moogle_crossover::Bottle::around(&game).unwrap();
    let lists = moogle_store_epic::epic_lists(&bottle);
    let folder = lists[0].parent().unwrap();
    fs::create_dir_all(folder).unwrap();
    let written = Path::new(r"C:\Program Files\Epic Games\KH_1.5_2.5");
    write_manifest(
        folder,
        "LauncherInstalled.dat",
        vec![epic_entry(0, written, "1.0.0.10_WW")],
    );

    let limits = DiscoveryLimits::default();
    let found = |lists: &[PathBuf]| {
        let report = discover_epic(HostPlatform::MacOs, lists, &[], &limits);
        assert!(report.warnings.is_empty(), "{:?}", report.warnings);
        let root = report.installations[0].root.canonicalize().unwrap();
        assert_eq!(root, game.canonicalize().unwrap());
    };
    found(&lists);

    // The new launcher keeps its list with the things of each person.
    let data = disk.join("users/crossover/AppData/Local/com.epicgames.eglv2");
    write_journal(&data, &[change("1", 0, written, "1.0.0.10_WW")]);
    let lists = moogle_store_epic::epic_lists(&bottle);
    assert_eq!(lists.len(), 2);
    found(&lists[..1]);
    found(&lists);
}

/// A line of the list of the new launcher.
fn change(id: &str, product_index: usize, root: &Path, version: &str) -> Value {
    json!({
        "installationId": id,
        "complete": true,
        "dir": root,
        "platform": "Windows",
        "namespace": KH_PRODUCTS[product_index].epic_namespace_id,
        "itemId": format!("item-{product_index}"),
        "artifactId": format!("app-{product_index}"),
        "version": version,
        "writtenAt": "2027-01-02T12:58:04Z"
    })
}

fn write_journal(folder: &Path, changes: &[Value]) -> PathBuf {
    let about = json!({ "version": 1, "writtenAt": "2026-12-30T07:40:59Z", "entries": 1 });
    let lines = std::iter::once(&about)
        .chain(changes)
        .map(|line| format!("{line}\n"));
    fs::create_dir_all(folder).unwrap();
    let path = folder.join("installations.jsonl");
    fs::write(&path, lines.collect::<String>()).unwrap();
    path
}

#[test]
fn finds_the_collections_of_the_new_launcher() {
    let temp = TempDir::new().unwrap();
    let [first, old, third, melody] =
        ["KH_1.5_2.5", "Old folder", "KH_3", "KH_MoM"].map(|name| temp.path().join(name));
    for folder in [&first, &old, &third, &melody] {
        fs::create_dir_all(folder).unwrap();
    }
    let mut downloading = change("3", 2, &third, "");
    downloading.as_object_mut().unwrap().remove("version");
    downloading["complete"] = json!(false);
    downloading["pendingVersion"] = json!("1.0.0.0");
    let removed = json!({ "deleted": true, "installationId": "4", "writtenAt": "2027-01-02" });
    let changes = [
        change("1", 0, &old, "1.0.0.9_WW"),
        change("4", 3, &melody, "1.0.0.1"),
        change("1", 0, &first, "1.0.0.10_WW"),
        downloading,
        removed,
    ];
    let limits = DiscoveryLimits::default();
    let find = |list: &Path, limits: &DiscoveryLimits| {
        discover_epic(HostPlatform::Windows, &[list.to_owned()], &[], limits)
    };

    let list = write_journal(temp.path(), &changes);
    let report = find(&list, &limits);
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    assert_eq!(
        report.installations.len(),
        1,
        "one is not ready, one is gone"
    );
    assert_eq!(report.installations[0].root, first);
    assert_eq!(report.installations[0].app_version, "1.0.0.10_WW");

    // The launcher is writing the next line.
    let mut text = fs::read_to_string(&list).unwrap();
    text.push_str(&change("3", 2, &third, "1.0.0.0-CL-1065258").to_string());
    fs::write(&list, format!("{text}\n{{\"installationId\":\"9")).unwrap();
    let report = find(&list, &limits);
    assert_eq!(report.installations.len(), 2);
    assert_eq!(report.installations[1].product.id, "kh3");
    assert_eq!(
        launch_address(&report, &third).as_deref(),
        Some(
            "com.epicgames.launcher://apps/0712176b5e3e49bfa8866c0ee1359f2d%3Aitem-2%3Aapp-2?action=launch&silent=true"
        )
    );

    let few = DiscoveryLimits {
        max_installations: 1,
        ..limits
    };
    assert!(
        find(&list, &few).warnings[0]
            .message
            .contains("maximum is 1")
    );
}
