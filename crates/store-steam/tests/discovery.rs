use moogle_domain::HostPlatform;
use moogle_store_steam::{DiscoveryLimits, discover_steam};
use std::fs;
use std::path::{Path, PathBuf};
use tempfile::TempDir;

fn write_app_manifest(
    steamapps: &Path,
    file_app_id: &str,
    manifest_app_id: &str,
    install_dir: &str,
    build_id: &str,
) {
    fs::create_dir_all(steamapps).expect("create steamapps");
    let manifest = format!(
        r#""AppState"
{{
    "appid" "{manifest_app_id}"
    "name" "Synthetic Kingdom Hearts product"
    "StateFlags" "4"
    "installdir" "{install_dir}"
    "buildid" "{build_id}"
    "SizeOnDisk" "42"
}}
"#
    );
    fs::write(
        steamapps.join(format!("appmanifest_{file_app_id}.acf")),
        manifest,
    )
    .expect("write app manifest");
}

fn escaped_vdf_path(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "\\\\")
}

fn write_library_folders(steamapps: &Path, libraries: &[PathBuf]) {
    fs::create_dir_all(steamapps).expect("create primary steamapps");
    let mut text = String::from("\"libraryfolders\"\n{\n");
    for (index, library) in libraries.iter().enumerate() {
        text.push_str(&format!(
            "    \"{index}\"\n    {{\n        \"path\" \"{}\"\n        \"apps\" {{}}\n    }}\n",
            escaped_vdf_path(library)
        ));
    }
    text.push_str("}\n");
    fs::write(steamapps.join("libraryfolders.vdf"), text).expect("write library folders");
}

#[test]
fn discovers_a_known_product_from_an_explicit_steam_root() {
    let directory = TempDir::new().expect("create temp directory");
    let steamapps = directory.path().join("steamapps");
    fs::create_dir_all(steamapps.join("common").join("KH_1_5_2_5")).expect("create product root");
    write_app_manifest(&steamapps, "2552430", "2552430", "KH_1_5_2_5", "12345678");

    let report = discover_steam(
        HostPlatform::Linux,
        &[directory.path().to_path_buf()],
        &DiscoveryLimits::default(),
    );

    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    assert_eq!(report.installations.len(), 1);
    let installation = &report.installations[0];
    assert_eq!(installation.product.steam_app_id, Some("2552430"));
    assert_eq!(installation.product.games.len(), 4);
    assert_eq!(installation.build_id, "12345678");
    assert_eq!(installation.state_flags.as_deref(), Some("4"));
    assert_eq!(installation.host, HostPlatform::Linux);
    assert_eq!(installation.evidence.len(), 4);
}

#[test]
fn follows_only_libraries_declared_by_an_explicit_root() {
    let directory = TempDir::new().expect("create temp directory");
    let primary = directory.path().join("primary");
    let secondary = directory.path().join("secondary");
    let secondary_steamapps = secondary.join("steamapps");
    fs::create_dir_all(secondary_steamapps.join("common").join("KH_2_8"))
        .expect("create linked product root");
    write_app_manifest(&secondary_steamapps, "2552440", "2552440", "KH_2_8", "42");
    write_library_folders(&primary.join("steamapps"), &[primary.clone(), secondary]);

    let report = discover_steam(
        HostPlatform::Windows,
        &[primary],
        &DiscoveryLimits::default(),
    );

    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    assert_eq!(report.installations.len(), 1);
    assert_eq!(
        report.installations[0].product.steam_app_id,
        Some("2552440")
    );
}

#[test]
fn wrong_app_id_and_unsafe_install_paths_are_warnings_not_installations() {
    let directory = TempDir::new().expect("create temp directory");
    let steamapps = directory.path().join("steamapps");
    fs::create_dir_all(steamapps.join("common")).expect("create common root");
    write_app_manifest(&steamapps, "2552430", "999", "KH", "123");
    write_app_manifest(&steamapps, "2552440", "2552440", "../escape", "123");

    let report = discover_steam(
        HostPlatform::MacOs,
        &[directory.path().to_path_buf()],
        &DiscoveryLimits::default(),
    );

    assert!(report.installations.is_empty());
    assert_eq!(report.warnings.len(), 2);
    assert!(
        report
            .warnings
            .iter()
            .any(|warning| warning.message.contains("expected '2552430'"))
    );
    assert!(
        report
            .warnings
            .iter()
            .any(|warning| warning.message.contains("safe relative path"))
    );
}

#[test]
fn enforces_manifest_size_before_parsing() {
    let directory = TempDir::new().expect("create temp directory");
    let steamapps = directory.path().join("steamapps");
    fs::create_dir_all(&steamapps).expect("create steamapps");
    fs::write(
        steamapps.join("appmanifest_2552450.acf"),
        "a file larger than the synthetic limit",
    )
    .expect("write oversized fixture");
    let limits = DiscoveryLimits {
        max_app_manifest_bytes: 4,
        ..DiscoveryLimits::default()
    };

    let report = discover_steam(
        HostPlatform::Other("test".to_owned()),
        &[steamapps],
        &limits,
    );

    assert!(report.installations.is_empty());
    assert_eq!(report.warnings.len(), 1);
    assert!(report.warnings[0].message.contains("maximum is 4"));
}

#[test]
fn keeps_one_slot_when_stale_libraries_contain_the_same_product() {
    let directory = TempDir::new().expect("create temp directory");
    let primary = directory.path().join("primary");
    let secondary = directory.path().join("secondary");
    for library in [&primary, &secondary] {
        let steamapps = library.join("steamapps");
        fs::create_dir_all(steamapps.join("common").join("KH3"))
            .expect("create duplicate product root");
        write_app_manifest(&steamapps, "2552450", "2552450", "KH3", "777");
    }
    write_library_folders(&primary.join("steamapps"), &[primary.clone(), secondary]);

    let report = discover_steam(
        HostPlatform::Windows,
        &[primary],
        &DiscoveryLimits::default(),
    );

    assert_eq!(report.installations.len(), 1);
    assert_eq!(
        report.installations[0].product.steam_app_id,
        Some("2552450")
    );
    assert_eq!(report.warnings.len(), 1);
    assert!(
        report.warnings[0]
            .message
            .contains("duplicate Steam installation")
    );
}

/// The Steam of a bottle writes the paths of its own Windows.
#[test]
fn finds_the_collections_of_the_steam_of_a_bottle() {
    let temp = TempDir::new().unwrap();
    let disk = temp.path().join("Bottles/Steam/drive_c");
    let library = disk.join("Games/Library");
    let game = library.join("steamapps/common/KH");
    fs::create_dir_all(&game).unwrap();
    let bottle = moogle_crossover::Bottle::around(&game).unwrap();
    let steam = moogle_store_steam::steam_folders(&bottle);
    let written = [r"C:\Program Files (x86)\Steam", r"C:\Games\Library"].map(PathBuf::from);
    write_library_folders(&steam[0].join("steamapps"), &written);
    write_app_manifest(&library.join("steamapps"), "2552430", "2552430", "KH", "1");

    let limits = DiscoveryLimits::default();
    let report = discover_steam(HostPlatform::MacOs, &steam, &limits);
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    let found = report.installations[0].root.canonicalize().unwrap();
    assert_eq!(found, game.canonicalize().unwrap());
}
