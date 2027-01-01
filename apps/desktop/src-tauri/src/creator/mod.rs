//! Makes mods from a folder of the player. The game is only read.

pub(crate) mod extraction;
pub(crate) mod installed;

use moogle_mod_creator::{
    ChosenFile, Error, FolderReview, GameFiles, ModDetails, ModIcon, OptionReview, Progress,
    PublishedFiles, SavedFolder, add_option, create, create_folder, create_for_release,
    published_files, remove_option, review,
};
use moogle_source_download::GitHub;
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::imports::jobs::{CANCELLED, Job};
use crate::imports::{publish_created, session};
use crate::library::summary::ModSummary;
use crate::system::folders::check_folder;
use crate::system::host::display_path;
use installed::{Compared, Installed, Place};

const NO_SPACE: &str = "not enough free space";

/// The files of the player, and the game that they are for.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Source {
    folder: PathBuf,
    game: String,
    /// Where the game is, if it is installed.
    root: Option<PathBuf>,
    /// For the games that are encrypted. It is only used now, and it is never saved.
    key: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Review {
    #[serde(flatten)]
    folder: FolderReview,
    compared: Compared,
}

/// Where the new mod goes.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind", content = "path")]
pub(crate) enum Destination {
    Library,
    /// A `.khmod` file.
    File(PathBuf),
    /// A new folder inside this one, with a `mod.yml`.
    Folder(String),
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CreatedMod {
    review: Review,
    /// The file or the folder of the mod. Nothing when it was added to the library.
    path: Option<String>,
    /// The folder has the large files apart, for a release of GitHub.
    has_release: bool,
    imported_mod: Option<ModSummary>,
}

#[tauri::command]
pub(crate) async fn review_mod_folder(
    app: tauri::AppHandle,
    source: Source,
    operation_id: String,
) -> Result<Review, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let job = Job::start(&app, operation_id)?;
        let (review, ()) = make(&job, &source, |files, progress| {
            review(&source.folder, &source.game, files, progress).map(|review| (review, ()))
        })?;
        Ok(review)
    })
    .await
    .map_err(|error| error.to_string())?
}

/// Makes the folder for the files of a new option.
#[tauri::command(async)]
pub(crate) fn add_mod_option(folder: PathBuf, name: &str) -> Result<OptionReview, String> {
    add_option(&folder, name).map_err(|error| text_of(&error))
}

/// Returns where its files are now, if it had any.
#[tauri::command(async)]
pub(crate) fn remove_mod_option(folder: PathBuf, name: &str) -> Result<Option<String>, String> {
    let moved = remove_option(&folder, name).map_err(|error| text_of(&error))?;
    Ok(moved.map(|folder| display_path(&folder)))
}

/// The files of the last release of a repository, for a mod that uses them.
#[tauri::command]
pub(crate) async fn published_mod_files(
    app: tauri::AppHandle,
    repository: String,
    game: String,
    operation_id: String,
) -> Result<PublishedFiles, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let job = Job::start(&app, operation_id)?;
        let found = published_files(&GitHub::default(), &repository, &game, &progress_of(&job));
        found.map_err(|error| text_of(&error))
    })
    .await
    .map_err(|error| error.to_string())?
}

/// Makes a folder inside `destination` with the `mod.yml` of a mod whose files are in a release.
#[tauri::command(async)]
pub(crate) fn create_release_mod(
    game: &str,
    details: ModDetails,
    files: Vec<ChosenFile>,
    destination: &str,
) -> Result<String, String> {
    let destination = check_folder(destination)?;
    let folder = create_for_release(game, &details, &files, &destination);
    folder
        .map(|folder| display_path(&folder))
        .map_err(|error| text_of(&error))
}

#[tauri::command(async)]
pub(crate) fn read_mod_icon(path: PathBuf) -> Result<ModIcon, String> {
    moogle_mod_creator::read_icon(&path).map_err(|error| error.to_string())
}

#[tauri::command]
pub(crate) async fn create_mod(
    app: tauri::AppHandle,
    source: Source,
    details: ModDetails,
    destination: Destination,
    operation_id: String,
) -> Result<CreatedMod, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let job = Job::start(&app, operation_id)?;
        let (review, saved) = match destination {
            Destination::File(path) => {
                let path = with_extension(path);
                let review = make_package(&job, &source, &details, &path)?;
                let has_release = false;
                (review, SavedFolder { path, has_release })
            }
            Destination::Folder(folder) => {
                let folder = check_folder(&folder)?;
                make(&job, &source, |files, progress| {
                    let Source {
                        folder: root, game, ..
                    } = &source;
                    create_folder(root, game, files, &details, &folder, progress)
                })?
            }
            Destination::Library => {
                let directory = session(&app)?;
                let output = directory.path().join("created.khmod");
                let review = make_package(&job, &source, &details, &output)?;
                let imported_mod = publish_created(&app, &job, directory.path(), &output)?;
                return Ok(CreatedMod {
                    review,
                    path: None,
                    has_release: false,
                    imported_mod: Some(imported_mod),
                });
            }
        };
        Ok(CreatedMod {
            review,
            path: Some(display_path(&saved.path)),
            has_release: saved.has_release,
            imported_mod: None,
        })
    })
    .await
    .map_err(|error| error.to_string())?
}

fn make_package(
    job: &Job,
    source: &Source,
    details: &ModDetails,
    output: &Path,
) -> Result<Review, String> {
    let (review, ()) = make(job, source, |files, progress| {
        create(
            &source.folder,
            &source.game,
            files,
            details,
            output,
            progress,
        )
        .map(|review| (review, ()))
    })?;
    Ok(review)
}

/// Runs `work` with the files of the game. The folder can have changed since the player saw what
/// it has, so it is read again.
fn make<T>(
    job: &Job,
    source: &Source,
    work: impl FnOnce(Option<&dyn GameFiles>, Progress<'_>) -> Result<(FolderReview, T), Error>,
) -> Result<(Review, T), String> {
    let progress = progress_of(job);
    let place = Place {
        root: source.root.as_deref(),
        key: source.key.as_deref(),
    };
    let installed = Installed::open(&source.game, place, &progress)?;
    job.check()?;
    let made = installed.with_files(|files| work(files, &progress));
    let (folder, made) = made.map_err(|error| text_of(&error))?;
    let review = Review {
        folder,
        compared: installed.compared(),
    };
    Ok((review, made))
}

/// The window of the system lets the player write a name without extension.
fn with_extension(path: PathBuf) -> PathBuf {
    let is_mod = path
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("khmod"));
    if is_mod {
        return path;
    }
    let mut name = path.into_os_string();
    name.push(".khmod");
    name.into()
}

fn text_of(error: &Error) -> String {
    match error {
        Error::Cancelled => CANCELLED.into(),
        Error::Io(error) if error.kind() == ErrorKind::StorageFull => NO_SPACE.into(),
        error => error.to_string(),
    }
}

/// Tells the window how the work goes, at most ten times per second.
fn progress_of(job: &Job) -> impl Fn(&str, u64, u64) -> bool + '_ {
    let last = RefCell::new((String::new(), Instant::now()));
    move |stage, done, total| {
        let mut last = last.borrow_mut();
        if last.0 != stage || last.1.elapsed() >= Duration::from_millis(100) {
            job.progress(stage, done, (total > 0).then_some(total));
            *last = (stage.to_owned(), Instant::now());
        }
        job.check().is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_always_ends_as_a_mod() {
        for (path, expected) in [
            ("a/mod.khmod", "a/mod.khmod"),
            ("a/mod.KHMOD", "a/mod.KHMOD"),
            ("a/mod", "a/mod.khmod"),
            ("a/mod v1.2", "a/mod v1.2.khmod"),
        ] {
            assert_eq!(with_extension(path.into()), PathBuf::from(expected));
        }
    }
}
