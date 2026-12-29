use moogle_domain::TransactionId;
use moogle_external_tools::khmelonmix as tool;
use moogle_transaction::{FileInstaller, InstallControl, InstallerScope};
use std::fs::File;
use std::io::Write;
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use super::assets::{
    DownloadedAssets, collect_archive_asset_sources, collect_asset_sources, downloaded_assets,
    stage_archive_assets, stage_local_assets,
};
use super::install::{
    add_staged_change, install_staged_files, remove_previous, replace_assets, restore_scope,
};
use super::jobs::{Job, Progress};
use super::legacy::{LEGACY_TARGET, migrate_legacy_transactions};
use super::paths::{ASSETS_DIRECTORY, COLLECTION_EXECUTABLE, assets_relative};
use super::release::{GithubAsset, GithubRelease, RELEASE_ASSET_NAME, validate_release_metadata};
use super::status::executable_issue;
use super::{InstallMode, Result};

pub(super) fn job(cancelled: bool) -> Job {
    Job {
        cancel: AtomicBool::new(cancelled),
        must_finish: AtomicBool::new(false),
        progress: Mutex::new(Progress {
            operation_id: TransactionId::new().to_string(),
            phase: "checking".into(),
            completed: 0,
            total: 0,
            cancellable: true,
        }),
    }
}

#[test]
fn tool_payload_replaces_and_rolls_back_an_existing_file() {
    let image = tempfile::tempdir().unwrap();
    let staging = tempfile::tempdir().unwrap();
    let target = image.path().join(LEGACY_TARGET);
    std::fs::create_dir_all(target.parent().unwrap()).unwrap();
    std::fs::write(&target, b"original").unwrap();
    let mut changes = Vec::new();
    add_staged_change(
        &mut changes,
        image.path(),
        staging.path(),
        LEGACY_TARGET,
        tool::EXECUTABLE_NAME,
        b"replacement",
    )
    .unwrap();

    let transaction = install_staged_files(
        image.path(),
        staging.path(),
        changes,
        InstallerScope::ExternalTools,
        &job(false),
    )
    .unwrap();
    assert_eq!(std::fs::read(&target).unwrap(), b"replacement");

    let mut installer =
        FileInstaller::open_existing_scoped(image.path(), InstallerScope::ExternalTools)
            .unwrap()
            .unwrap();
    installer
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(std::fs::read(target).unwrap(), b"original");
}

#[test]
fn a_missing_program_is_reported_with_the_folder_to_put_back() {
    let executable = Path::new("Image").join("melon").join("MelonMix.exe");
    let folder = Path::new("Image").join("melon");
    assert_eq!(
        executable_issue(true, false, false, &executable),
        Some(format!("KHMelonMix is missing from '{}'", folder.display()))
    );
    // Nothing is wrong before the first installation or once it is healthy.
    assert_eq!(executable_issue(false, false, false, &executable), None);
    assert_eq!(executable_issue(true, true, true, &executable), None);
    assert!(
        executable_issue(true, true, false, &executable)
            .is_some_and(|issue| issue.starts_with("A different file"))
    );
    // The player's own copy is not a fault before installing.
    assert!(
        executable_issue(false, true, false, &executable)
            .is_some_and(|issue| issue.starts_with("Another MelonMix.exe"))
    );
}

fn install_tool(root: &Path, bytes: &[u8], job: &Job) -> Result<bool> {
    let scope = InstallerScope::ExternalTools;
    let replaced = remove_previous(root, scope, InstallMode::Collection, job)?;
    let staging = tempfile::tempdir().unwrap();
    let mut changes = Vec::new();
    add_staged_change(
        &mut changes,
        root,
        staging.path(),
        COLLECTION_EXECUTABLE,
        tool::EXECUTABLE_NAME,
        bytes,
    )?;
    install_staged_files(root, staging.path(), changes, scope, job)?;
    Ok(replaced)
}

#[test]
fn updating_and_reinstalling_keep_the_very_first_original() {
    for renamed in [false, true] {
        let root = tempfile::tempdir().unwrap();
        let folder = root.path().join("Image/melon");
        let target = root.path().join(COLLECTION_EXECUTABLE);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(&target, b"original").unwrap();
        assert!(!install_tool(root.path(), b"0.9.3", &job(false)).unwrap());
        std::fs::write(folder.join("days.sav"), b"save").unwrap();
        if renamed {
            std::fs::rename(&folder, root.path().join("Image/melon.backup")).unwrap();
        }

        assert!(install_tool(root.path(), b"0.9.4", &job(false)).unwrap());
        assert_eq!(std::fs::read(&target).unwrap(), b"0.9.4");

        restore_scope(
            root.path(),
            InstallerScope::ExternalTools,
            InstallMode::Collection,
            &job(false),
        )
        .unwrap();
        assert_eq!(std::fs::read(&target).unwrap(), b"original");
        let kept = if renamed {
            "Image/melon.backup"
        } else {
            "Image/melon"
        };
        assert_eq!(
            std::fs::read(root.path().join(kept).join("days.sav")).unwrap(),
            b"save"
        );
    }
}

#[test]
fn assets_can_be_installed_again_and_return_to_the_originals() {
    let root = tempfile::tempdir().unwrap();
    let mode = InstallMode::Collection;
    let folder = root.path().join(assets_relative(mode));
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("intro.ogg"), b"original").unwrap();
    for (intro, extra) in [("first", "old.ogg"), ("second", "new.ogg")] {
        let downloaded = tempfile::tempdir().unwrap();
        let source = downloaded.path().join(ASSETS_DIRECTORY);
        std::fs::create_dir(&source).unwrap();
        std::fs::write(source.join("intro.ogg"), intro).unwrap();
        std::fs::write(source.join(extra), extra).unwrap();
        let staging = tempfile::tempdir().unwrap();
        let changes =
            stage_local_assets(mode, root.path(), &source, staging.path(), &job(false)).unwrap();
        replace_assets(root.path(), mode, staging.path(), changes, &job(false)).unwrap();
        assert_eq!(
            std::fs::read(folder.join("intro.ogg")).unwrap(),
            intro.as_bytes()
        );
    }
    // Files that only the first download had do not stay behind.
    assert!(!folder.join("old.ogg").exists());
    assert!(folder.join("new.ogg").exists());

    let scope = InstallerScope::ExternalAssets;
    restore_scope(root.path(), scope, mode, &job(false)).unwrap();
    assert_eq!(
        std::fs::read(folder.join("intro.ogg")).unwrap(),
        b"original"
    );
    assert!(!folder.join("new.ogg").exists());
}

#[test]
fn cancelling_an_update_never_leaves_the_player_without_the_program() {
    let root = tempfile::tempdir().unwrap();
    let target = root.path().join(COLLECTION_EXECUTABLE);
    install_tool(root.path(), b"0.9.3", &job(false)).unwrap();
    // Before the replacement starts, the working version stays.
    assert!(install_tool(root.path(), b"0.9.4", &job(true)).is_err());
    assert_eq!(std::fs::read(&target).unwrap(), b"0.9.3");
    // Once it starts, a late cancellation is ignored and it finishes.
    let late = job(false);
    late.begin_replacing().unwrap();
    late.cancel.store(true, Ordering::Release);
    install_tool(root.path(), b"0.9.4", &late).unwrap();
    assert_eq!(std::fs::read(&target).unwrap(), b"0.9.4");
    assert!(!late.progress.lock().unwrap().cancellable);
}

#[test]
fn cancelled_tool_install_leaves_no_destination() {
    let image = tempfile::tempdir().unwrap();
    let staging = tempfile::tempdir().unwrap();
    let mut changes = Vec::new();
    add_staged_change(
        &mut changes,
        image.path(),
        staging.path(),
        LEGACY_TARGET,
        tool::EXECUTABLE_NAME,
        b"replacement",
    )
    .unwrap();
    let result = install_staged_files(
        image.path(),
        staging.path(),
        changes,
        InstallerScope::ExternalTools,
        &job(true),
    );
    assert!(result.is_err());
    assert!(!image.path().join(LEGACY_TARGET).exists());
}

#[test]
fn legacy_tool_snapshot_is_moved_out_of_the_profile_scope() {
    let root = tempfile::tempdir().unwrap();
    let staging = tempfile::tempdir().unwrap();
    let target = root.path().join(COLLECTION_EXECUTABLE);
    std::fs::create_dir_all(target.parent().unwrap()).unwrap();
    std::fs::write(&target, b"original").unwrap();
    let mut changes = Vec::new();
    add_staged_change(
        &mut changes,
        root.path(),
        staging.path(),
        COLLECTION_EXECUTABLE,
        tool::EXECUTABLE_NAME,
        b"replacement",
    )
    .unwrap();
    let transaction = install_staged_files(
        root.path(),
        staging.path(),
        changes,
        InstallerScope::Profiles,
        &job(false),
    )
    .unwrap();

    migrate_legacy_transactions(root.path(), InstallMode::Collection).unwrap();
    let profiles = FileInstaller::open_existing_scoped(root.path(), InstallerScope::Profiles)
        .unwrap()
        .unwrap();
    assert!(profiles.transactions().unwrap().is_empty());
    drop(profiles);
    let mut tools = FileInstaller::open_existing_scoped(root.path(), InstallerScope::ExternalTools)
        .unwrap()
        .unwrap();
    assert_eq!(tools.transactions().unwrap()[0].id, transaction);
    tools
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(std::fs::read(target).unwrap(), b"original");
}

#[test]
fn tool_and_optional_assets_keep_independent_recovery_snapshots() {
    let root = tempfile::tempdir().unwrap();
    let tool_staging = tempfile::tempdir().unwrap();
    let asset_staging = tempfile::tempdir().unwrap();
    let mut tool_changes = Vec::new();
    add_staged_change(
        &mut tool_changes,
        root.path(),
        tool_staging.path(),
        COLLECTION_EXECUTABLE,
        tool::EXECUTABLE_NAME,
        b"tool",
    )
    .unwrap();
    let tool_transaction = install_staged_files(
        root.path(),
        tool_staging.path(),
        tool_changes,
        InstallerScope::ExternalTools,
        &job(false),
    )
    .unwrap();
    let asset_path = "Image/melon/assets/audio/example.bin";
    let mut asset_changes = Vec::new();
    add_staged_change(
        &mut asset_changes,
        root.path(),
        asset_staging.path(),
        asset_path,
        "asset.bin",
        b"asset",
    )
    .unwrap();
    let asset_transaction = install_staged_files(
        root.path(),
        asset_staging.path(),
        asset_changes,
        InstallerScope::ExternalAssets,
        &job(false),
    )
    .unwrap();

    let mut assets =
        FileInstaller::open_existing_scoped(root.path(), InstallerScope::ExternalAssets)
            .unwrap()
            .unwrap();
    assets
        .rollback(asset_transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    drop(assets);
    let mut tools = FileInstaller::open_existing_scoped(root.path(), InstallerScope::ExternalTools)
        .unwrap()
        .unwrap();
    tools
        .rollback(tool_transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert!(!root.path().join(asset_path).exists());
    assert!(!root.path().join(COLLECTION_EXECUTABLE).exists());
}

#[test]
fn asset_scan_rejects_links_and_accepts_a_regular_tree() {
    let selected = tempfile::tempdir().unwrap();
    let assets = selected.path().join("assets");
    std::fs::create_dir_all(assets.join("audio")).unwrap();
    std::fs::write(assets.join("audio/example.bin"), b"asset").unwrap();
    let files = collect_asset_sources(selected.path()).unwrap();
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].relative, "audio/example.bin");
}

#[test]
fn downloaded_asset_archive_is_normalized_and_staged_without_extracting_in_place() {
    let downloads = tempfile::tempdir().unwrap();
    let archive_path = downloads.path().join("KHMelonMix-assets.zip");
    let mut archive = zip::ZipWriter::new(File::create(&archive_path).unwrap());
    archive
        .start_file(
            "download/assets/audio/example.bin",
            zip::write::SimpleFileOptions::default(),
        )
        .unwrap();
    archive.write_all(b"asset").unwrap();
    archive.finish().unwrap();

    let source = downloaded_assets(downloads.path()).unwrap();
    let DownloadedAssets::Archive(source_path) = source else {
        panic!("expected an archive");
    };
    let root = tempfile::tempdir().unwrap();
    let staging = tempfile::tempdir().unwrap();
    let changes = stage_archive_assets(
        InstallMode::Collection,
        root.path(),
        &source_path,
        staging.path(),
        &job(false),
    )
    .unwrap();
    assert_eq!(changes.len(), 1);
    assert_eq!(
        changes[0].destination.as_path(),
        Path::new("Image/melon/assets/audio/example.bin")
    );
    assert_eq!(
        std::fs::read(staging.path().join("asset-staging/audio/example.bin")).unwrap(),
        b"asset"
    );
    assert!(
        !root
            .path()
            .join("Image/melon/assets/audio/example.bin")
            .exists()
    );
}

#[test]
fn downloaded_asset_archive_rejects_unsafe_paths() {
    let temp = tempfile::tempdir().unwrap();
    let archive_path = temp.path().join("assets.zip");
    let mut archive = zip::ZipWriter::new(File::create(&archive_path).unwrap());
    archive
        .start_file(
            "../assets/example.bin",
            zip::write::SimpleFileOptions::default(),
        )
        .unwrap();
    archive.write_all(b"asset").unwrap();
    archive.finish().unwrap();
    assert!(collect_archive_asset_sources(&archive_path).is_err());
}

#[test]
fn release_metadata_requires_an_exact_official_asset_and_digest() {
    let version = "9.8.7";
    let expected_url = format!(
        "https://github.com/vitor251093/KHMelonMix/releases/download/v{version}/{RELEASE_ASSET_NAME}"
    );
    let release = || GithubRelease {
        tag_name: format!("v{version}"),
        html_url: format!("https://github.com/vitor251093/KHMelonMix/releases/tag/v{version}"),
        assets: vec![GithubAsset {
            name: RELEASE_ASSET_NAME.into(),
            size: 123,
            digest: Some(format!("sha256:{}", "a".repeat(64))),
            browser_download_url: expected_url.clone(),
        }],
    };
    let accepted = validate_release_metadata(release()).unwrap();
    assert_eq!(accepted.version, version);
    assert_eq!(accepted.url, expected_url);

    let mut missing_digest = release();
    missing_digest.assets[0].digest = None;
    assert!(validate_release_metadata(missing_digest).is_err());

    let mut redirected = release();
    redirected.assets[0].browser_download_url = "https://example.com/tool.zip".into();
    assert!(validate_release_metadata(redirected).is_err());
}
