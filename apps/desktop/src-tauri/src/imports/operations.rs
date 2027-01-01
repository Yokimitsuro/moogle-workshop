use moogle_library::ModLibrary;
use moogle_repository_import::{DetachedRepository, RepositoryOption, RepositoryReview};
use moogle_source_download::SourceKind;
use std::path::{Path, PathBuf};
use tauri::Manager as _;
use tempfile::TempDir;

use super::commands::{ExternalDownloadResponse, ImportAnswers};
use super::dependencies::copies_of;
use super::jobs::{Job, Pending, PendingReview};
use super::messages::{InstalledMod, LuaCheck, Output, Request};
use super::publish::{Choices, Purpose, publish, publish_many};
use super::staging::session;
use super::worker::worker;
use crate::library::LibraryState;
use crate::library::origin::{is_from_repository, origin_of};
use crate::library::store::{app_library_store, package_key};
use crate::library::summary::ModSummary;

fn retain_review(
    app: &tauri::AppHandle,
    job: &Job,
    directory: TempDir,
    mut repository: DetachedRepository,
    kind: &str,
) -> Result<RepositoryReview, String> {
    if !repository
        .checkout
        .canonicalize()
        .map_err(|error| error.to_string())?
        .starts_with(
            directory
                .path()
                .canonicalize()
                .map_err(|error| error.to_string())?,
        )
    {
        return Err("Checkout escaped staging directory".into());
    }
    if let Ok(library) = app_library_store(app)?.load() {
        mark_used(&library, &repository.url, &mut repository.review.options);
        mark_installed(&library, &mut repository.review);
    }
    let review = repository.review.clone();
    job.commit()?;
    let old = app
        .state::<Pending>()
        .lock()
        .map_err(|error| error.to_string())?
        .replace(PendingReview {
            _directory: directory,
            repository,
            kind: kind.to_owned(),
        });
    drop(old);
    Ok(review)
}

/// Finds the options that the player has on, for when the same mod is added again.
pub(super) fn mark_used(library: &ModLibrary, url: &str, options: &mut [RepositoryOption]) {
    let installed = installed_mods(library);
    let copies = copies_of(url, &installed);
    let mods = library.profiles.iter().flat_map(|profile| &profile.mods);
    let used = mods.filter(|used| {
        copies
            .iter()
            .any(|copy| copy.id == used.package.mod_id.as_str())
    });
    for id in used.flat_map(|used| &used.enabled_options) {
        for option in options.iter_mut().filter(|option| option.id == *id) {
            option.is_on = true;
        }
    }
}

/// Finds which of the other mods that it needs are already in the library, for the same game.
pub(super) fn mark_installed(library: &ModLibrary, review: &mut RepositoryReview) {
    let installed = installed_mods(library);
    let game = review.detected_game.as_ref().map(|game| format!(".{game}"));
    for dependency in &mut review.dependencies {
        let copies = copies_of(&dependency.url, &installed);
        let is_for_game = |id: &str| game.as_ref().is_none_or(|game| id.ends_with(game.as_str()));
        dependency.is_installed = copies.iter().any(|copy| is_for_game(&copy.id));
    }
}

pub fn inspect(app: tauri::AppHandle, id: String, url: String) -> Result<RepositoryReview, String> {
    let job = Job::start(&app, id)?;
    let directory = session(&app)?;
    let Output::Review(repository) = worker(
        &job,
        Request::Inspect {
            url,
            directory: directory.path().to_owned(),
        },
    )?
    else {
        return Err("Unexpected worker result".into());
    };
    retain_review(&app, &job, directory, *repository, "git-repository")
}

pub fn inspect_archive(
    app: tauri::AppHandle,
    id: String,
    path: String,
) -> Result<RepositoryReview, String> {
    let path = PathBuf::from(path);
    if !path.is_absolute() || !is_archive_path(&path) {
        return Err("Select an absolute path of a supported mod archive.".into());
    }
    let job = Job::start(&app, id)?;
    let directory = session(&app)?;
    let Output::Review(repository) = worker(
        &job,
        Request::InspectArchive {
            path,
            directory: directory.path().to_owned(),
        },
    )?
    else {
        return Err("Unexpected worker result".into());
    };
    retain_review(&app, &job, directory, *repository, "legacy-archive")
}

fn is_archive_path(path: &Path) -> bool {
    let extension = path.extension().and_then(|extension| extension.to_str());
    extension.is_some_and(|extension| extension.eq_ignore_ascii_case("zip"))
        || path
            .to_str()
            .and_then(SourceKind::from_path)
            .is_some_and(SourceKind::is_archive)
}

pub fn inspect_archive_url(
    app: tauri::AppHandle,
    id: String,
    url: String,
) -> Result<RepositoryReview, String> {
    let job = Job::start(&app, id)?;
    let directory = session(&app)?;
    let Output::Review(repository) = worker(
        &job,
        Request::InspectArchiveUrl {
            url,
            directory: directory.path().to_owned(),
        },
    )?
    else {
        return Err("Unexpected worker result".into());
    };
    retain_review(&app, &job, directory, *repository, "legacy-archive")
}

pub fn inspect_pak(
    app: tauri::AppHandle,
    id: String,
    path: String,
) -> Result<crate::imports::unreal_pak::PakSourceReview, String> {
    let path = PathBuf::from(path);
    let job = Job::start(&app, id)?;
    let Output::PakReview(review) = worker(&job, Request::InspectPak { path })? else {
        return Err("Unexpected worker result".into());
    };
    job.commit()?;
    Ok(review)
}

pub fn import_pak(
    app: tauri::AppHandle,
    id: String,
    path: String,
    expected_sha256: String,
    game: String,
) -> Result<ExternalDownloadResponse, String> {
    let job = Job::start(&app, id)?;
    let directory = session(&app)?;
    let Output::Artifact(artifact) = worker(
        &job,
        Request::ImportPak {
            path: PathBuf::from(path),
            expected_sha256,
            directory: directory.path().to_owned(),
            game,
        },
    )?
    else {
        return Err("Unexpected worker result".into());
    };
    publish(&app, &job, directory.path(), artifact)
}

pub fn import(
    app: tauri::AppHandle,
    id: String,
    token: String,
    answers: &ImportAnswers,
) -> Result<ExternalDownloadResponse, String> {
    let job = Job::start(&app, id)?;
    let mut repository = app
        .state::<Pending>()
        .lock()
        .map_err(|error| error.to_string())?
        .as_ref()
        .filter(|pending| pending.repository.review.token == token)
        .map(|pending| pending.repository.clone())
        .ok_or("Esta revisión ya no está disponible. Vuelve a leer el mod.yml.")?;
    let kind = app
        .state::<Pending>()
        .lock()
        .map_err(|error| error.to_string())?
        .as_ref()
        .filter(|pending| pending.repository.review.token == token)
        .map(|pending| pending.kind.clone())
        .ok_or("This review is no longer available. Review the source again.")?;
    repository
        .choose_options(&answers.options)
        .map_err(|error| error.to_string())?;
    let asked = repository.review.options.iter();
    let asked = asked.map(|option| (option.id.clone(), answers.options.contains(&option.id)));
    let choices = Choices {
        places: &answers.places,
        options: &asked.collect::<Vec<_>>(),
    };
    // The worker rereads mod.yml; do not send the potentially large UI inventory.
    repository.review.files.clear();
    repository.review.icon = None;
    repository.review.previews.clear();
    repository.review.scripts.clear();
    repository.review.warnings.clear();
    let library = app_library_store(&app)?.load();
    let installed = installed_mods(&library.map_err(|error| error.to_string())?);
    let directory = session(&app)?;
    let Output::Artifacts(artifacts) = worker(
        &job,
        Request::Import {
            repository,
            directory: directory.path().to_owned(),
            game: answers.game.clone(),
            kind,
            installed,
        },
    )?
    else {
        return Err("Unexpected worker result".into());
    };
    let purpose = match &answers.profile {
        Some(name) => Purpose::Seed(name),
        None => Purpose::Add(choices),
    };
    let result = publish_many(&app, &job, directory.path(), artifacts, purpose)?;
    // A collection is read once, and gives one mod for each game.
    if !answers.more {
        let pending = app.state::<Pending>();
        let old = pending.lock().map_err(|error| error.to_string())?.take();
        drop(old);
    }
    Ok(result)
}

/// The mods that came from a repository. What did not change is not downloaded again.
fn installed_mods(library: &ModLibrary) -> Vec<InstalledMod> {
    let mods = library.packages.iter();
    let mods = mods.filter(|record| is_from_repository(record));
    mods.map(|record| {
        let options = record.variants.iter().flat_map(|variant| &variant.options);
        InstalledMod {
            id: record.key.mod_id.to_string(),
            package: record.path.clone(),
            options: options.map(|option| option.id.clone()).collect(),
        }
    })
    .collect()
}

/// Brings the last version of a mod, and of the ones that it needs, to the profiles that have it.
pub fn update(
    app: tauri::AppHandle,
    id: String,
    mod_id: String,
    version: String,
) -> Result<LibraryState, String> {
    let key = package_key(mod_id, version)?;
    let job = Job::start(&app, id)?;
    let store = app_library_store(&app)?;
    let library = store.load().map_err(|error| error.to_string())?;
    let record = library.packages.iter().find(|record| record.key == key);
    let origin = record
        .and_then(origin_of)
        .ok_or("This mod did not come from a repository")?;
    let installed = installed_mods(&library);
    let directory = session(&app)?;
    let Output::Artifacts(artifacts) = worker(
        &job,
        Request::Update {
            url: origin.url,
            directory: directory.path().to_owned(),
            game: origin.game,
            installed,
        },
    )?
    else {
        return Err("Unexpected worker result".into());
    };
    let latest = artifacts.last().and_then(|item| item.record.as_ref());
    if latest.is_none_or(|latest| latest.key.mod_id != key.mod_id) {
        return Err("The repository has another mod now".into());
    }
    publish_many(&app, &job, directory.path(), artifacts, Purpose::Update)?;
    let library = store.load().map_err(|error| error.to_string())?;
    Ok(LibraryState::new(&library))
}

pub fn download(
    app: tauri::AppHandle,
    id: String,
    url: String,
    game: Option<String>,
) -> Result<ExternalDownloadResponse, String> {
    let job = Job::start(&app, id)?;
    let directory = session(&app)?;
    let Output::Artifact(artifact) = worker(
        &job,
        Request::Download {
            url,
            directory: directory.path().to_owned(),
            game,
        },
    )?
    else {
        return Err("Unexpected worker result".into());
    };
    publish(&app, &job, directory.path(), artifact)
}

pub fn import_local(app: tauri::AppHandle, id: String, path: String) -> Result<ModSummary, String> {
    let job = Job::start(&app, id)?;
    let directory = session(&app)?;
    let Output::Artifact(artifact) = worker(
        &job,
        Request::ImportLocal {
            path: PathBuf::from(path),
            directory: directory.path().to_owned(),
        },
    )?
    else {
        return Err("Unexpected worker result".into());
    };
    publish(&app, &job, directory.path(), artifact)?
        .imported_mod
        .ok_or_else(|| "Import worker returned an unverified package".into())
}

#[tauri::command]
pub async fn validate_repository_lua(
    app: tauri::AppHandle,
    operation_id: String,
    token: String,
) -> Result<Vec<LuaCheck>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let job = Job::start(&app, operation_id)?;
        let mut repository = app
            .state::<Pending>()
            .lock()
            .map_err(|error| error.to_string())?
            .as_ref()
            .filter(|pending| pending.repository.review.token == token)
            .map(|pending| pending.repository.clone())
            .ok_or("Esta revisión ya no está disponible. Vuelve a leer el mod.yml.")?;
        repository.review.files.clear();
        repository.review.icon = None;
        repository.review.previews.clear();
        repository.review.warnings.clear();
        let Output::Lua(checks) = worker(&job, Request::Lua { repository })? else {
            return Err("Unexpected worker result".into());
        };
        Ok(checks)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mods_of_other_programs_can_be_chosen() {
        for name in ["a.zip", "a.KH1PCPATCH", "a.days", "DDD Sora.recoded"] {
            assert!(is_archive_path(Path::new(name)), "{name}");
        }
        for name in ["a.khmod", "a.pak", "a.exe", "zip", "days"] {
            assert!(!is_archive_path(Path::new(name)), "{name}");
        }
    }
}
