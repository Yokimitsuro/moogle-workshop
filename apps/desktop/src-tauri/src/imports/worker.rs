use moogle_library::PackageRecord;
use moogle_profile_planner::package_record;
use moogle_repository_import::{
    inspect_legacy_archive_with_progress, inspect_repository_with_progress,
};
use moogle_source_download::{SourceKind, download_with_progress};
use std::cell::RefCell;
use std::io::{self, BufRead, BufReader, Read};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use super::dependencies::import_repository_graph;
use super::jobs::Job;
use super::messages::{Artifact, LuaCheck, MAX_MESSAGE, Message, Output, Request, write_message};
use super::publish::stage_local_package;
use crate::host::display_path;
use crate::library::store::open_local_package;

const WORKER_ARGUMENT: &str = "--moogle-import-worker";

struct ChildGuard(Child);

impl Drop for ChildGuard {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

pub(super) fn worker(job: &Job, request: Request) -> Result<Output, String> {
    job.check()?;
    let timeout = if matches!(&request, Request::Lua { .. }) {
        Duration::from_secs(10)
    } else {
        Duration::from_secs(2 * 60 * 60)
    };
    let mut command = Command::new(std::env::current_exe().map_err(|error| error.to_string())?);
    command
        .arg(WORKER_ARGUMENT)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000); // CREATE_NO_WINDOW; no console flash.
    }
    let mut child = ChildGuard(command.spawn().map_err(|error| error.to_string())?);
    // Large reviewed manifests are not sent back to the helper: only its descriptor is needed.
    let mut input = child.0.stdin.take().ok_or("Worker stdin unavailable")?;
    serde_json::to_writer(&mut input, &request).map_err(|error| error.to_string())?;
    drop(input);
    let stdout = child.0.stdout.take().ok_or("Worker stdout unavailable")?;
    let (sender, receiver) = mpsc::sync_channel(16);
    let reader = std::thread::spawn(move || {
        let mut reader = BufReader::new(stdout);
        loop {
            let mut bytes = Vec::new();
            let count = reader
                .by_ref()
                .take(MAX_MESSAGE + 1)
                .read_until(b'\n', &mut bytes);
            let message = match count {
                Ok(0) => break,
                Ok(_) if bytes.len() as u64 <= MAX_MESSAGE => {
                    serde_json::from_slice::<Message>(&bytes).map_err(|error| error.to_string())
                }
                Ok(_) => Err("Worker message exceeds limit".to_owned()),
                Err(error) => Err(error.to_string()),
            };
            let terminal = !matches!(&message, Ok(Message::Progress { .. }));
            if sender.send(message).is_err() || terminal {
                break;
            }
        }
    });
    let started = Instant::now();
    let result = loop {
        if let Err(error) = job.check() {
            break Err(error);
        }
        if started.elapsed() > timeout {
            break Err("Import operation timed out".into());
        }
        match receiver.recv_timeout(Duration::from_millis(80)) {
            Ok(Ok(Message::Progress {
                stage,
                completed,
                total,
            })) => job.progress(&stage, completed, total),
            Ok(Ok(Message::Done(output))) => break Ok(*output),
            Ok(Ok(Message::Failed(error))) | Ok(Err(error)) => break Err(error),
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                break Err("Import worker stopped unexpectedly".into());
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
    };
    // Kill and reap before releasing any temporary directory or the active job.
    drop(child);
    drop(receiver);
    let _ = reader.join();
    job.check()?;
    result
}

/// Called before constructing Tauri so helper processes never open a window.
pub fn run_worker_if_requested() -> bool {
    if std::env::args().nth(1).as_deref() != Some(WORKER_ARGUMENT) {
        return false;
    }
    let result = (|| -> Result<Output, String> {
        let mut bytes = Vec::new();
        io::stdin()
            .take(2 * 1024 * 1024 + 1)
            .read_to_end(&mut bytes)
            .map_err(|error| error.to_string())?;
        if bytes.len() > 2 * 1024 * 1024 {
            return Err("Worker request exceeds limit".into());
        }
        let request = serde_json::from_slice(&bytes).map_err(|error| error.to_string())?;
        let last = RefCell::new((String::new(), Instant::now()));
        let progress = |stage: &str, completed: u64, total: Option<u64>| {
            let mut last = last.borrow_mut();
            if last.0 != stage
                || last.1.elapsed() >= Duration::from_millis(100)
                || total == Some(completed)
            {
                let _ = write_message(&Message::Progress {
                    stage: stage.to_owned(),
                    completed,
                    total,
                });
                *last = (stage.to_owned(), Instant::now());
            }
        };
        let verify = |path: String| -> Result<PackageRecord, String> {
            let (_, package) = open_local_package(path)?;
            package
                .verify_all_with_progress(&|current, total| {
                    progress("verifying", current, Some(total))
                })
                .map_err(|error| error.to_string())?;
            Ok(package_record(&package))
        };
        match request {
            Request::Inspect { url, directory } => {
                let repository = inspect_repository_with_progress(&url, &directory, &progress)
                    .map_err(|error| error.to_string())?;
                Ok(Output::Review(repository.detach()))
            }
            Request::InspectArchive { path, directory } => {
                let repository = inspect_legacy_archive_with_progress(&path, &directory, &progress)
                    .map_err(|error| error.to_string())?;
                Ok(Output::Review(repository.detach()))
            }
            Request::InspectArchiveUrl { url, directory } => {
                progress("connecting", 0, None);
                let downloaded = download_with_progress(&url, &directory, &|current, total| {
                    progress("downloading", current, total)
                })
                .map_err(|error| error.to_string())?;
                if !matches!(
                    downloaded.kind,
                    SourceKind::Kh1PcPatch
                        | SourceKind::Kh2PcPatch
                        | SourceKind::ComPcPatch
                        | SourceKind::BbsPcPatch
                        | SourceKind::DddPcPatch
                ) {
                    return Err("The URL is not a recognized KHPCPatchManager archive.".into());
                }
                let repository =
                    inspect_legacy_archive_with_progress(&downloaded.path, &directory, &progress)
                        .map_err(|error| error.to_string())?;
                Ok(Output::Review(repository.detach()))
            }
            Request::InspectPak { path } => {
                let review =
                    crate::imports::unreal_pak::inspect_source(&path, &|current, total| {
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
                let wrapped = crate::imports::unreal_pak::wrap_local(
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
            } => Ok(Output::Artifacts(import_repository_graph(
                repository, &directory, game, &progress, &verify, &kind,
            )?)),
            Request::Download {
                url,
                directory,
                game,
            } => {
                progress("connecting", 0, None);
                let downloaded = download_with_progress(&url, &directory, &|current, total| {
                    progress("downloading", current, total)
                })
                .map_err(|error| error.to_string())?;
                let (path, sha256, size, record) = match downloaded.kind {
                    SourceKind::Khmod => {
                        let record = verify(display_path(&downloaded.path))?;
                        (
                            downloaded.path,
                            downloaded.sha256,
                            downloaded.size,
                            Some(record),
                        )
                    }
                    SourceKind::UnrealPak => {
                        let game = game.as_deref().ok_or(
                            "Choose Birth by Sleep 0.2 or KINGDOM HEARTS III before importing this PAK.",
                        )?;
                        let wrapped = crate::imports::unreal_pak::wrap(
                            &downloaded.path,
                            &downloaded.sha256,
                            downloaded.size,
                            &url,
                            game,
                            &directory,
                            &|current, total| progress("wrapping-pak", current, Some(total)),
                        )?;
                        let record = verify(display_path(&wrapped.path))?;
                        (wrapped.path, wrapped.sha256, wrapped.size, Some(record))
                    }
                    _ => (downloaded.path, downloaded.sha256, downloaded.size, None),
                };
                Ok(Output::Artifact(Artifact {
                    path,
                    kind: downloaded.kind.as_str().into(),
                    sha256,
                    size,
                    record,
                }))
            }
            Request::ImportLocal { path, directory } => Ok(Output::Artifact(stage_local_package(
                &path, &directory, &progress, &verify,
            )?)),
            Request::Lua { repository } => {
                let total = repository.review.scripts.len() as u64;
                let mut checks = Vec::new();
                progress("lua", 0, Some(total));
                for (index, script) in repository.review.scripts.iter().enumerate() {
                    let result = repository
                        .reviewed_script(index)
                        .map_err(|error| error.to_string())
                        .and_then(|bytes| {
                            moogle_lua_runtime::validate_source(&bytes)
                                .map_err(|error| error.to_string())
                        });
                    checks.push(LuaCheck {
                        target: script.target.clone(),
                        valid: result.is_ok(),
                        error: result.err(),
                    });
                    progress("lua", index as u64 + 1, Some(total));
                }
                Ok(Output::Lua(checks))
            }
        }
    })();
    let message = match result {
        Ok(output) => Message::Done(Box::new(output)),
        Err(error) => Message::Failed(error),
    };
    let _ = write_message(&message);
    true
}
