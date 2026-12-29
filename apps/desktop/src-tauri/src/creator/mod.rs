//! Makes mods from a folder of the player. The game is only read.

pub(crate) mod extraction;
mod installed;

use moogle_mod_creator::{Error, FolderReview, ModDetails, ModIcon};
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::imports::jobs::{CANCELLED, Job};
use crate::imports::{publish_created, session};
use crate::library::summary::ModSummary;
use installed::{Compared, Installed};

/// The files of the player, and the game that they are for.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Source {
    folder: PathBuf,
    game: String,
    /// Where the game is, if it is installed.
    root: Option<PathBuf>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Review {
    #[serde(flatten)]
    folder: FolderReview,
    compared: Compared,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CreatedMod {
    review: Review,
    /// Only when it was added to the library.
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
        let progress = progress_of(&job);
        let installed = Installed::open(&source.game, source.root.as_deref(), &progress);
        job.check()?;
        installed.with_files(|files| {
            moogle_mod_creator::review(&source.folder, &source.game, files, &progress)
                .map(|folder| Review {
                    folder,
                    compared: installed.compared(),
                })
                .map_err(|error| text_of(&error))
        })
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command(async)]
pub(crate) fn read_mod_icon(path: PathBuf) -> Result<ModIcon, String> {
    moogle_mod_creator::read_icon(&path).map_err(|error| error.to_string())
}

/// Saves the mod in `destination`, or adds it to the library when there is none.
#[tauri::command]
pub(crate) async fn create_mod(
    app: tauri::AppHandle,
    source: Source,
    details: ModDetails,
    destination: Option<PathBuf>,
    operation_id: String,
) -> Result<CreatedMod, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let job = Job::start(&app, operation_id)?;
        if let Some(destination) = destination {
            let review = make(&job, &source, &details, &with_extension(destination))?;
            return Ok(CreatedMod {
                review,
                imported_mod: None,
            });
        }
        let directory = session(&app)?;
        let output = directory.path().join("created.khmod");
        let review = make(&job, &source, &details, &output)?;
        let imported_mod = publish_created(&app, &job, directory.path(), &output)?;
        Ok(CreatedMod {
            review,
            imported_mod: Some(imported_mod),
        })
    })
    .await
    .map_err(|error| error.to_string())?
}

fn make(job: &Job, source: &Source, details: &ModDetails, output: &Path) -> Result<Review, String> {
    let progress = progress_of(job);
    // The folder can have changed since the player saw what it has.
    let installed = Installed::open(&source.game, source.root.as_deref(), &progress);
    job.check()?;
    let folder = installed.with_files(|files| {
        moogle_mod_creator::create(
            &source.folder,
            &source.game,
            files,
            details,
            output,
            &progress,
        )
    });
    Ok(Review {
        folder: folder.map_err(|error| text_of(&error))?,
        compared: installed.compared(),
    })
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
