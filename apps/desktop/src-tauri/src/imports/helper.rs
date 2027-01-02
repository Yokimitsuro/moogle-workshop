//! The helper process. It reads the files of a mod, which can come from anywhere, and it can be
//! closed at any moment.

use moogle_library::PackageRecord;
use moogle_profile_planner::package_record;
use moogle_repository_import::{
    DetachedRepository, inspect_legacy_archive_with_progress, inspect_repository_with_progress,
};
use moogle_source_download::{QuarantinedSource, SourceKind, download_with_progress};
use std::cell::RefCell;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use super::dependencies::{download_repository, import_repository_graph};
use super::messages::{Artifact, LuaCheck, Message, Output, Request, write_message};
use super::publish::stage_local_package;
use super::unreal_pak;
use crate::library::store::open_local_package;
use crate::system::host::display_path;

pub(super) const HELPER_ARGUMENT: &str = "--moogle-import-worker";
const MAX_REQUEST: u64 = 2 * 1024 * 1024;

type Progress<'a> = dyn Fn(&str, u64, Option<u64>) + 'a;

/// It must be called before the interface starts, so this process never opens a window.
pub fn run_worker_if_requested() -> bool {
    if std::env::args().nth(1).as_deref() != Some(HELPER_ARGUMENT) {
        return false;
    }
    let reporter = Reporter::new();
    let progress = |stage: &str, completed, total| reporter.report(stage, completed, total);
    let message = match read_request().and_then(|request| run(request, &progress)) {
        Ok(output) => Message::Done(Box::new(output)),
        Err(error) => Message::Failed(error),
    };
    let _ = write_message(&message);
    true
}

fn read_request() -> Result<Request, String> {
    let mut bytes = Vec::new();
    io::stdin()
        .take(MAX_REQUEST + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;
    if bytes.len() as u64 > MAX_REQUEST {
        return Err("Worker request exceeds limit".into());
    }
    serde_json::from_slice(&bytes).map_err(|error| error.to_string())
}

/// Sends the progress, but not more than ten times per second.
struct Reporter(RefCell<(String, Instant)>);

impl Reporter {
    fn new() -> Self {
        Self(RefCell::new((String::new(), Instant::now())))
    }

    fn report(&self, stage: &str, completed: u64, total: Option<u64>) {
        let mut last = self.0.borrow_mut();
        if last.0 != stage
            || last.1.elapsed() >= Duration::from_millis(100)
            || total == Some(completed)
        {
            let message = Message::Progress {
                stage: stage.to_owned(),
                completed,
                total,
            };
            if write_message(&message).is_err() {
                // The application was closed, so nobody is waiting for this any more.
                std::process::exit(1);
            }
            *last = (stage.to_owned(), Instant::now());
        }
    }
}

fn run(request: Request, progress: &Progress<'_>) -> Result<Output, String> {
    let verify = |path: String| verify(path, progress);
    match request {
        Request::Inspect { url, directory } => {
            let repository = inspect_repository_with_progress(&url, &directory, progress)
                .map_err(|error| error.to_string())?;
            Ok(Output::Review(Box::new(repository.detach())))
        }
        Request::InspectArchive { path, directory } => inspect_archive(&path, &directory, progress),
        Request::InspectArchiveUrl { url, directory } => {
            inspect_archive_url(&url, &directory, progress)
        }
        Request::InspectPak { path } => {
            let review = unreal_pak::inspect_source(&path, &|current, total| {
                progress("inspecting-pak", current, Some(total))
            })?;
            Ok(Output::PakReview(review))
        }
        Request::ImportPak {
            path,
            expected_sha256,
            directory,
            game,
        } => {
            let wrapped = unreal_pak::wrap_local(
                &path,
                &expected_sha256,
                &game,
                &directory,
                &|current, total| progress("wrapping-pak", current, Some(total)),
            )?;
            let record = verify(display_path(&wrapped.path))?;
            Ok(Output::Artifact(Artifact {
                path: wrapped.path,
                kind: "unreal-pak".into(),
                sha256: wrapped.sha256,
                size: wrapped.size,
                record: Some(record),
            }))
        }
        Request::Import {
            repository,
            directory,
            game,
            kind,
            installed,
        } => Ok(Output::Artifacts(import_repository_graph(
            repository, &directory, game, &installed, progress, &verify, &kind,
        )?)),
        Request::Update {
            url,
            directory,
            game,
            installed,
        } => {
            let repository = download_repository(&url, &directory, &installed, progress)?;
            Ok(Output::Artifacts(import_repository_graph(
                repository,
                &directory,
                Some(game),
                &installed,
                progress,
                &verify,
                "git-repository",
            )?))
        }
        Request::Download {
            url,
            directory,
            game,
        } => download_mod(&url, &directory, game.as_deref(), progress),
        Request::ImportLocal { path, directory } => Ok(Output::Artifact(stage_local_package(
            &path, &directory, progress, &verify,
        )?)),
        Request::Lua { repository } => Ok(Output::Lua(check_scripts(&repository, progress))),
        Request::Tool {
            repository,
            directory,
        } => crate::tools::prepare(&repository, &directory, progress).map(Output::Tool),
        Request::PortSetup {
            product_id,
            directory,
        } => crate::installations::port_setup::fetch(&product_id, &directory, progress)
            .map(Output::PortSetup),
    }
}

/// Reads the whole mod and checks every file.
fn verify(path: String, progress: &Progress<'_>) -> Result<PackageRecord, String> {
    let (_, package) = open_local_package(path)?;
    package
        .verify_all_with_progress(&|current, total| progress("verifying", current, Some(total)))
        .map_err(|error| error.to_string())?;
    Ok(package_record(&package))
}

fn inspect_archive(
    path: &Path,
    directory: &Path,
    progress: &Progress<'_>,
) -> Result<Output, String> {
    let repository = inspect_legacy_archive_with_progress(path, directory, progress)
        .map_err(|error| error.to_string())?;
    Ok(Output::Review(Box::new(repository.detach())))
}

fn download(
    url: &str,
    directory: &Path,
    progress: &Progress<'_>,
) -> Result<QuarantinedSource, String> {
    progress("connecting", 0, None);
    download_with_progress(url, directory, &|current, total| {
        progress("downloading", current, total)
    })
    .map_err(|error| error.to_string())
}

fn inspect_archive_url(
    url: &str,
    directory: &Path,
    progress: &Progress<'_>,
) -> Result<Output, String> {
    let downloaded = download(url, directory, progress)?;
    if !matches!(
        downloaded.kind,
        SourceKind::Kh1PcPatch
            | SourceKind::Kh2PcPatch
            | SourceKind::ComPcPatch
            | SourceKind::BbsPcPatch
            | SourceKind::DddPcPatch
            | SourceKind::DaysProject
            | SourceKind::RecodedProject
    ) {
        return Err("The URL is not a recognized mod archive.".into());
    }
    inspect_archive(&downloaded.path, directory, progress)
}

/// Downloads a mod. A file of another kind is also returned, but without a record.
fn download_mod(
    url: &str,
    directory: &Path,
    game: Option<&str>,
    progress: &Progress<'_>,
) -> Result<Output, String> {
    let downloaded = download(url, directory, progress)?;
    let kind = downloaded.kind.as_str().into();
    let artifact = |path: PathBuf, sha256, size, record| Artifact {
        path,
        kind,
        sha256,
        size,
        record,
    };
    Ok(Output::Artifact(match downloaded.kind {
        SourceKind::Khmod => {
            let record = verify(display_path(&downloaded.path), progress)?;
            artifact(
                downloaded.path,
                downloaded.sha256,
                downloaded.size,
                Some(record),
            )
        }
        SourceKind::UnrealPak => {
            let wrapped = unreal_pak::wrap(
                &downloaded.path,
                &downloaded.sha256,
                downloaded.size,
                url,
                game.ok_or(
                    "Choose Birth by Sleep 0.2 or KINGDOM HEARTS III before importing this PAK.",
                )?,
                directory,
                &|current, total| progress("wrapping-pak", current, Some(total)),
            )?;
            let record = verify(display_path(&wrapped.path), progress)?;
            artifact(wrapped.path, wrapped.sha256, wrapped.size, Some(record))
        }
        _ => artifact(downloaded.path, downloaded.sha256, downloaded.size, None),
    }))
}

/// Checks that the scripts can be read. It does not run them.
fn check_scripts(repository: &DetachedRepository, progress: &Progress<'_>) -> Vec<LuaCheck> {
    let scripts = &repository.review.scripts;
    let total = scripts.len() as u64;
    let mut checks = Vec::new();
    progress("lua", 0, Some(total));
    for (index, script) in scripts.iter().enumerate() {
        let result = repository
            .reviewed_script(index)
            .map_err(|error| error.to_string())
            .and_then(|bytes| {
                moogle_lua_runtime::validate_source(&bytes).map_err(|error| error.to_string())
            });
        checks.push(LuaCheck {
            target: script.target.clone(),
            valid: result.is_ok(),
            error: result.err(),
        });
        progress("lua", index as u64 + 1, Some(total));
    }
    checks
}
