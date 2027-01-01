use moogle_domain::ProfileId;
use moogle_library::{ModLibrary, ModProfile, PackageDependency, PackageKey, PackageRecord};
use moogle_product_catalog::is_ds_game;
use moogle_profile_planner::package_record;
use moogle_repository_import::RepositoryDependencyReview;
use moogle_source_download::repository_name;
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tauri::Manager as _;
use tempfile::NamedTempFile;

use super::commands::ExternalDownloadResponse;
use super::jobs::Job;
use super::messages::Artifact;
use super::unreal_pak::hash_file;
use crate::library::origin::is_from_repository;
use crate::library::package_copies::remove_unused;
use crate::library::storage::Storage;
use crate::library::store::{LibraryWrite, app_library_store, open_local_package};
use crate::library::summary::{ModSummary, mod_summary_from_record};
use crate::profiles::assign::{add_missing_dependencies, set_options};
use crate::profiles::default_profile::{self, Prepared};
use crate::profiles::seed_profile;
use crate::system::host::display_path;

/// Copies and checks a mod of this computer, so the original can be moved or deleted.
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
    let mut copied = 0;
    let (size, sha256) = copy_and_hash(&mut input, &mut output, &mut |count| {
        copied += count;
        progress("copying", copied, Some(total));
        Ok(())
    })?;
    drop(output);
    let record = verify(display_path(&path))?;
    Ok(Artifact {
        path,
        kind: "khmod".into(),
        sha256,
        size,
        record: Some(record),
    })
}

/// Adds a mod that has just been made in this computer.
pub(crate) fn publish_created(
    app: &tauri::AppHandle,
    job: &Job,
    staging: &Path,
    path: &Path,
) -> Result<ModSummary, String> {
    let (_, package) = open_local_package(display_path(path))?;
    let artifact = Artifact {
        path: path.to_owned(),
        kind: "khmod".into(),
        sha256: hash_file(path)?,
        size: fs::metadata(path).map_err(|error| error.to_string())?.len(),
        record: Some(package_record(&package)),
    };
    drop(package);
    publish(app, job, staging, artifact)?
        .imported_mod
        .ok_or_else(|| "The new mod was not added to the library".into())
}

pub(super) fn publish(
    app: &tauri::AppHandle,
    job: &Job,
    staging: &Path,
    artifact: Artifact,
) -> Result<ExternalDownloadResponse, String> {
    publish_many(
        app,
        job,
        staging,
        vec![artifact],
        Purpose::Add(Choices::default()),
    )
}

/// Why the mods come to the library.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Purpose<'a> {
    /// They go to the profile of their game.
    Add(Choices<'a>),
    /// A seed goes to a new profile with this name, and the mods that it needs go only there.
    Seed(&'a str),
    /// Only the profiles that already had the mod get its new version.
    Update,
}

/// What the player answered before adding a mod.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Choices<'a> {
    /// The games that get it, when it works in several.
    pub places: &'a [String],
    /// The identifiers of the options that were asked, and whether each one is on.
    pub options: &'a [(String, bool)],
}

/// A copy in its final folder, but still with a temporary name.
struct StagedArtifact {
    temporary: NamedTempFile,
    target: PathBuf,
    artifact: Artifact,
}

impl StagedArtifact {
    /// What the library will know about the mod.
    fn record(&self) -> PackageRecord {
        let record = self.artifact.record.as_ref();
        PackageRecord {
            path: self.target.clone(),
            ..record.expect("verified artifact has a record").clone()
        }
    }
}

/// The library with the new mods. It is not saved yet.
pub(super) struct LibraryUpdate {
    pub(super) library: ModLibrary,
    pub(super) summaries: Vec<ModSummary>,
    /// Copies of the same or older versions, which will not be used any more.
    pub(super) replaced: Vec<PathBuf>,
}

/// Adds the files to the application. The mods go to the library, all of them or none.
pub(super) fn publish_many(
    app: &tauri::AppHandle,
    job: &Job,
    staging: &Path,
    artifacts: Vec<Artifact>,
    purpose: Purpose<'_>,
) -> Result<ExternalDownloadResponse, String> {
    let verified = are_verified(&artifacts)?;
    let destination = if verified {
        let storage = Storage::read(app)?;
        storage.require_folder()?;
        storage.packages()
    } else {
        let data = app.path().app_data_dir();
        data.map_err(|error| error.to_string())?.join("quarantine")
    };
    fs::create_dir_all(&destination).map_err(|error| error.to_string())?;
    let staged = stage(job, staging, &destination, artifacts)?;

    let lock = app.state::<LibraryWrite>();
    let _guard = lock.lock().map_err(|error| error.to_string())?;
    let primary = staged.last().expect("non-empty artifact set");
    let mut needed = None;
    let update = if verified {
        let library = app_library_store(app)?
            .load()
            .map_err(|error| error.to_string())?;
        let is_playable = |game: &str| has_days(app, game);
        let records: Vec<_> = staged.iter().map(StagedArtifact::record).collect();
        needed = needed_first(&library, &records);
        if needed.is_some() {
            None
        } else {
            Some(add_to_library(library, records, purpose, &is_playable)?)
        }
    } else {
        None
    };
    job.commit()?;
    let mut response = ExternalDownloadResponse {
        kind: primary.artifact.kind.clone(),
        state: if verified { "imported" } else { "quarantined" }.into(),
        path: display_path(&primary.target),
        sha256: primary.artifact.sha256.clone(),
        size: primary.artifact.size,
        reused: false,
        verified,
        imported_mod: None,
        imported_dependencies: Vec::new(),
    };
    if needed.is_some() {
        response.state = "needs-mods".into();
        response.imported_mod = needed;
        return Ok(response);
    }
    let published = persist(staged)?;
    if let Some(mut update) = update {
        if let Err(error) = app_library_store(app)?.save(&update.library) {
            let cleanup = cleanup_published(&published);
            return Err(match cleanup {
                Some(cleanup) => format!("{error}. Imported package cleanup failed: {cleanup}"),
                None => error.to_string(),
            });
        }
        remove_unused(&destination, &update.library, &update.replaced);
        response.imported_mod = update.summaries.pop();
        response.imported_dependencies = update.summaries;
    }
    Ok(response)
}

/// The last mod, when it needs others that are missing and it says where they are in GitHub. Then it
/// must be added after them.
pub(super) fn needed_first(library: &ModLibrary, records: &[PackageRecord]) -> Option<ModSummary> {
    let record = records.last()?;
    let is_missing = |needed: &&PackageDependency| {
        let mut known = library.packages.iter().chain(records);
        !needed.optional && !known.any(|other| other.key.mod_id == needed.mod_id)
    };
    let missing = record.dependencies.iter().filter(is_missing);
    let needed: Vec<_> = missing
        .filter_map(|needed| {
            let url = needed.url.clone()?;
            Some(RepositoryDependencyReview {
                name: repository_name(&url)?,
                url,
                is_installed: false,
            })
        })
        .collect();
    if needed.is_empty() {
        return None;
    }
    let mut summary = mod_summary_from_record(record);
    summary.needed = needed;
    Some(summary)
}

/// Whether they are mods. Another kind of file can only come alone.
fn are_verified(artifacts: &[Artifact]) -> Result<bool, String> {
    if artifacts.is_empty() {
        return Err("Import worker returned an empty artifact set".into());
    }
    let verified = artifacts.iter().all(|artifact| artifact.record.is_some());
    if !verified && artifacts.iter().any(|artifact| artifact.record.is_some()) {
        return Err("Import worker returned a mixed verified artifact set".into());
    }
    if !verified && artifacts.len() != 1 {
        return Err("Only one unverified download may be published at a time".into());
    }
    Ok(verified)
}

/// Brings the files to their final folder, and checks each one.
fn stage(
    job: &Job,
    staging: &Path,
    destination: &Path,
    artifacts: Vec<Artifact>,
) -> Result<Vec<StagedArtifact>, String> {
    let staging = staging.canonicalize().map_err(|error| error.to_string())?;
    let total = artifacts.iter().try_fold(0_u64, |total, artifact| {
        total
            .checked_add(artifact.size)
            .ok_or("Artifact batch size overflow")
    })?;
    let mut completed = 0;
    let mut last_report = Instant::now();
    job.progress("copying", 0, Some(total));
    let mut advance = |count: u64| {
        completed += count;
        if last_report.elapsed() > Duration::from_millis(100) {
            job.progress("copying", completed, Some(total));
            last_report = Instant::now();
        }
        job.check()
    };
    let mut staged = Vec::with_capacity(artifacts.len());
    for (index, artifact) in artifacts.into_iter().enumerate() {
        let path = artifact
            .path
            .canonicalize()
            .map_err(|error| error.to_string())?;
        if !path.starts_with(&staging) {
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
        let temporary = bring(&path, destination, &artifact, &mut advance)?;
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
    job.progress("copying", total, Some(total));
    Ok(staged)
}

/// Moves a file, or copies it when it is in another disk.
fn bring(
    source: &Path,
    folder: &Path,
    artifact: &Artifact,
    advance: &mut dyn FnMut(u64) -> Result<(), String>,
) -> Result<NamedTempFile, String> {
    let mut temporary = NamedTempFile::new_in(folder).map_err(|error| error.to_string())?;
    let (empty, path) = temporary.into_parts();
    // Windows does not replace an open file.
    drop(empty);
    let moved = fs::rename(source, &path).is_ok();
    let file = File::options().read(true).write(true).open(&path);
    temporary = NamedTempFile::from_parts(file.map_err(|error| error.to_string())?, path);
    if moved {
        copy_checked(temporary.path(), &mut io::sink(), artifact, advance)?;
    } else {
        copy_checked(source, &mut temporary, artifact, advance)?;
    }
    Ok(temporary)
}

fn copy_checked(
    source: &Path,
    output: &mut impl Write,
    artifact: &Artifact,
    advance: &mut dyn FnMut(u64) -> Result<(), String>,
) -> Result<(), String> {
    let mut input = File::open(source).map_err(|error| error.to_string())?;
    let (size, sha256) = copy_and_hash(&mut input, output, advance)?;
    if size != artifact.size {
        return Err("Artifact size changed".into());
    }
    if sha256 != artifact.sha256 {
        return Err("Artifact digest changed".into());
    }
    Ok(())
}

/// Copies everything, and returns its size and SHA-256. `advance` gets the bytes of each step, and
/// can stop the copy.
fn copy_and_hash(
    input: &mut impl Read,
    output: &mut impl Write,
    advance: &mut dyn FnMut(u64) -> Result<(), String>,
) -> Result<(u64, String), String> {
    let mut buffer = vec![0; 256 * 1024];
    let mut size = 0;
    let mut digest = Sha256::new();
    advance(0)?;
    loop {
        let count = input.read(&mut buffer).map_err(|error| error.to_string())?;
        if count == 0 {
            return Ok((size, format!("{:x}", digest.finalize())));
        }
        output
            .write_all(&buffer[..count])
            .map_err(|error| error.to_string())?;
        digest.update(&buffer[..count]);
        size += count as u64;
        advance(count as u64)?;
    }
}

/// Whether the player can play 358/2 Days there.
fn has_days(app: &tauri::AppHandle, game: &str) -> bool {
    if is_ds_game(game) {
        return crate::khmelonmix::has_days(app);
    }
    let ports = moogle_installed_ports::discover_ports();
    ports.iter().any(|port| port.product.games.contains(&game))
}

pub(super) fn add_to_library(
    mut library: ModLibrary,
    records: Vec<PackageRecord>,
    purpose: Purpose<'_>,
    is_playable: &dyn Fn(&str) -> bool,
) -> Result<LibraryUpdate, String> {
    let mut summaries = Vec::new();
    let mut replaced = Vec::new();
    // The ones before are the mods that it needs.
    let main = records.last().map(|record| record.key.clone());
    for record in records {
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
        let updated = if is_from_repository(&record) {
            update_profiles(&mut library, &record, &mut replaced)?
        } else {
            Vec::new()
        };
        let prepared = match purpose {
            Purpose::Add(Choices { places, .. }) if updated.is_empty() || !places.is_empty() => {
                default_profile::prepare(&mut library, &record, places, is_playable)?
            }
            Purpose::Seed(name) if main.as_ref() == Some(&record.key) => Prepared {
                profiles: seed_profile::prepare(&mut library, &record, name)?,
                needs_choice: false,
            },
            _ => Prepared {
                profiles: updated,
                needs_choice: false,
            },
        };
        if let Purpose::Add(Choices { options, .. }) = purpose
            && main.as_ref() == Some(&record.key)
        {
            for profile in profiles_with(&library, &record.key) {
                set_options(&mut library, profile, &record.key.mod_id, options)?;
            }
        }
        let mut summary = mod_summary_from_record(&record);
        summary.auto_profile_ids = prepared.profiles.iter().map(ToString::to_string).collect();
        summary.needs_profile = prepared.needs_choice;
        summaries.push(summary);
    }
    Ok(LibraryUpdate {
        library,
        summaries,
        replaced,
    })
}

fn profiles_with(library: &ModLibrary, key: &PackageKey) -> Vec<ProfileId> {
    let has_mod = |profile: &&ModProfile| {
        profile
            .mods
            .iter()
            .any(|selection| selection.package == *key)
    };
    let profiles = library.profiles.iter().filter(has_mod);
    profiles.map(|profile| profile.id).collect()
}

/// The mod takes the place of its older versions. Returns the profiles that had one.
fn update_profiles(
    library: &mut ModLibrary,
    record: &PackageRecord,
    replaced: &mut Vec<PathBuf>,
) -> Result<Vec<ProfileId>, String> {
    let older = library
        .replace_other_releases(&record.key)
        .map_err(|error| error.to_string())?;
    for profile in &older.profiles {
        add_missing_dependencies(library, *profile, &record.key.mod_id)?;
    }
    replaced.extend(older.packages.into_iter().map(|package| package.path));
    Ok(older.profiles)
}

/// Gives the files their final names. If one fails, it removes the others.
fn persist(staged: Vec<StagedArtifact>) -> Result<Vec<PathBuf>, String> {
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
    Ok(published)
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
