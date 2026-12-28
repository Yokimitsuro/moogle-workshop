use moogle_library::PackageRecord;
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tauri::Manager as _;
use tempfile::NamedTempFile;

use super::commands::ExternalDownloadResponse;
use super::jobs::Job;
use super::messages::Artifact;
use crate::host::display_path;
use crate::library::store::{LibraryWrite, app_library_store, open_local_package};
use crate::library::summary::mod_summary_from_record;

/// Copies a user-selected package into staging and verifies that copy, so the
/// library never depends on a file the user may move, change or delete.
pub(super) fn stage_local_package(
    source: &Path,
    directory: &Path,
    progress: &dyn Fn(&str, u64, Option<u64>),
    verify: &dyn Fn(String) -> Result<PackageRecord, String>,
) -> Result<Artifact, String> {
    let (source, _) = open_local_package(display_path(source))?;
    let mut input = File::open(&source).map_err(|error| error.to_string())?;
    let total = input.metadata().map_err(|error| error.to_string())?.len();
    let path = directory.join("local.khmod");
    let mut output = File::create_new(&path).map_err(|error| error.to_string())?;
    let mut buffer = vec![0; 256 * 1024];
    let mut size = 0;
    let mut digest = Sha256::new();
    progress("copying", 0, Some(total));
    loop {
        let count = input.read(&mut buffer).map_err(|error| error.to_string())?;
        if count == 0 {
            break;
        }
        output
            .write_all(&buffer[..count])
            .map_err(|error| error.to_string())?;
        digest.update(&buffer[..count]);
        size += count as u64;
        progress("copying", size, Some(total));
    }
    drop(output);
    let record = verify(display_path(&path))?;
    Ok(Artifact {
        path,
        kind: "khmod".into(),
        sha256: format!("{:x}", digest.finalize()),
        size,
        record: Some(record),
    })
}

pub(super) fn publish(
    app: &tauri::AppHandle,
    job: &Job,
    staging: &Path,
    artifact: Artifact,
) -> Result<ExternalDownloadResponse, String> {
    publish_many(app, job, staging, vec![artifact])
}

struct StagedArtifact {
    temporary: NamedTempFile,
    target: PathBuf,
    artifact: Artifact,
}

fn cleanup_published(paths: &[PathBuf]) -> Option<String> {
    let failures = paths
        .iter()
        .filter_map(|path| {
            fs::remove_file(path)
                .err()
                .map(|error| format!("{}: {error}", display_path(path)))
        })
        .collect::<Vec<_>>();
    (!failures.is_empty()).then(|| failures.join("; "))
}

pub(super) fn publish_many(
    app: &tauri::AppHandle,
    job: &Job,
    staging: &Path,
    artifacts: Vec<Artifact>,
) -> Result<ExternalDownloadResponse, String> {
    if artifacts.is_empty() {
        return Err("Import worker returned an empty artifact set".into());
    }
    let verified = artifacts.iter().all(|artifact| artifact.record.is_some());
    if artifacts
        .iter()
        .any(|artifact| artifact.record.is_some() != verified)
    {
        return Err("Import worker returned a mixed verified artifact set".into());
    }
    if !verified && artifacts.len() != 1 {
        return Err("Only one unverified download may be published at a time".into());
    }
    let canonical_staging = staging.canonicalize().map_err(|error| error.to_string())?;
    let destination = app
        .path()
        .app_data_dir()
        .map_err(|error| error.to_string())?
        .join(if verified { "packages" } else { "quarantine" });
    fs::create_dir_all(&destination).map_err(|error| error.to_string())?;
    let total = artifacts.iter().try_fold(0_u64, |total, artifact| {
        total
            .checked_add(artifact.size)
            .ok_or("Artifact batch size overflow")
    })?;
    let mut completed = 0;
    let mut last_report = Instant::now();
    let mut staged = Vec::with_capacity(artifacts.len());
    job.progress("copying", 0, Some(total));
    for (index, artifact) in artifacts.into_iter().enumerate() {
        let path = artifact
            .path
            .canonicalize()
            .map_err(|error| error.to_string())?;
        if !path.starts_with(&canonical_staging) {
            return Err("Artifact escaped staging directory".into());
        }
        let extension = path
            .extension()
            .and_then(|value| value.to_str())
            .ok_or("Missing artifact extension")?;
        let target = destination.join(format!(
            "{}-{}-{index}.{extension}",
            artifact.sha256, job.id
        ));
        let mut temporary =
            NamedTempFile::new_in(&destination).map_err(|error| error.to_string())?;
        let mut input = File::open(&path).map_err(|error| error.to_string())?;
        let mut buffer = [0; 256 * 1024];
        let mut artifact_bytes = 0;
        let mut digest = Sha256::new();
        loop {
            job.check()?;
            let count = input.read(&mut buffer).map_err(|error| error.to_string())?;
            if count == 0 {
                break;
            }
            temporary
                .write_all(&buffer[..count])
                .map_err(|error| error.to_string())?;
            digest.update(&buffer[..count]);
            artifact_bytes += count as u64;
            completed += count as u64;
            if last_report.elapsed() > Duration::from_millis(100) {
                job.progress("copying", completed, Some(total));
                last_report = Instant::now();
            }
        }
        if artifact_bytes != artifact.size {
            return Err("Artifact size changed".into());
        }
        if format!("{:x}", digest.finalize()) != artifact.sha256 {
            return Err("Artifact digest changed".into());
        }
        temporary
            .as_file()
            .sync_all()
            .map_err(|error| error.to_string())?;
        staged.push(StagedArtifact {
            temporary,
            target,
            artifact,
        });
    }
    job.progress("copying", completed, Some(total));

    let lock = app.state::<LibraryWrite>();
    let _guard = lock.lock().map_err(|error| error.to_string())?;
    let mut summaries = Vec::new();
    let mut replaced = Vec::new();
    let candidate = if verified {
        let store = app_library_store(app)?;
        let mut library = store.load().map_err(|error| error.to_string())?;
        for item in &mut staged {
            let record = item
                .artifact
                .record
                .as_mut()
                .expect("verified artifact has a record");
            record.path = item.target.clone();
            replaced.extend(
                library
                    .packages
                    .iter()
                    .filter(|existing| existing.key == record.key)
                    .map(|existing| existing.path.clone()),
            );
            library
                .import_package(record.clone())
                .map_err(|error| error.to_string())?;
            let mut summary = mod_summary_from_record(record);
            summary.auto_profile_id =
                crate::profiles::default_profile::prepare(&mut library, record)?
                    .map(|id| id.to_string());
            summaries.push(summary);
        }
        Some(library)
    } else {
        None
    };

    job.commit()?;
    let primary = staged.last().expect("non-empty artifact set");
    let response_kind = primary.artifact.kind.clone();
    let response_path = display_path(&primary.target);
    let response_sha256 = primary.artifact.sha256.clone();
    let response_size = primary.artifact.size;
    let mut published = Vec::with_capacity(staged.len());
    for item in staged {
        let target = item.target;
        match item.temporary.persist_noclobber(&target) {
            Ok(_) => published.push(target),
            Err(error) => {
                let cleanup = cleanup_published(&published);
                return Err(match cleanup {
                    Some(cleanup) => format!(
                        "Could not publish the complete dependency set: {error}. Cleanup failed: {cleanup}"
                    ),
                    None => format!("Could not publish the complete dependency set: {error}"),
                });
            }
        }
    }
    if let Some(library) = candidate {
        if let Err(error) = app_library_store(app)?.save(&library) {
            let cleanup = cleanup_published(&published);
            return Err(match cleanup {
                Some(cleanup) => format!("{error}. Imported package cleanup failed: {cleanup}"),
                None => error.to_string(),
            });
        }
        // Importing the same release again replaces its entry, so its earlier copy is unused.
        crate::library::package_copies::remove_unused(&destination, &library, &replaced);
    }
    let imported_mod = summaries.pop();
    Ok(ExternalDownloadResponse {
        kind: response_kind,
        state: if verified { "imported" } else { "quarantined" }.into(),
        path: response_path,
        sha256: response_sha256,
        size: response_size,
        reused: false,
        verified,
        imported_mod,
        imported_dependencies: summaries,
    })
}
