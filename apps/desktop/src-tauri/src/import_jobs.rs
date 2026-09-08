//! Killable, hidden helper processes. Helpers never write the library or game.
use super::*;
use moogle_repository_import::{DetachedRepository, inspect_repository_with_progress};
use moogle_source_download::download_with_progress;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::cell::RefCell;
use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::process::{Child, Command, Stdio};
use std::sync::{
    Arc,
    atomic::{AtomicU8, Ordering},
    mpsc,
};
use std::time::{Duration, Instant};
use tauri::Emitter;
use tempfile::{NamedTempFile, TempDir};

const CANCELLED: &str = "operation_cancelled";
const MAX_MESSAGE: u64 = 32 * 1024 * 1024;
const WORKER_ARGUMENT: &str = "--moogle-import-worker";

fn request_cancellation(state: &AtomicU8) -> bool {
    state
        .compare_exchange(0, 1, Ordering::AcqRel, Ordering::Acquire)
        .is_ok()
        || state.load(Ordering::Acquire) == 1
}

fn begin_commit(state: &AtomicU8) -> Result<(), String> {
    state
        .compare_exchange(0, 2, Ordering::AcqRel, Ordering::Acquire)
        .map(|_| ())
        .map_err(|_| CANCELLED.to_owned())
}

#[derive(Default)]
pub struct Jobs(Mutex<Option<Active>>);
struct Active {
    id: String,
    state: Arc<AtomicU8>,
}
struct Job {
    app: tauri::AppHandle,
    id: String,
    state: Arc<AtomicU8>,
}
pub struct PendingReview {
    _directory: TempDir,
    repository: DetachedRepository,
}
pub type Pending = Mutex<Option<PendingReview>>;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    operation_id: String,
    stage: String,
    completed: u64,
    total: Option<u64>,
    cancellable: bool,
}

#[derive(Serialize, Deserialize)]
enum Request {
    Inspect {
        url: String,
        directory: PathBuf,
    },
    Import {
        repository: DetachedRepository,
        directory: PathBuf,
        game: Option<String>,
    },
    Download {
        url: String,
        directory: PathBuf,
    },
    Verify {
        path: String,
    },
    Lua {
        repository: DetachedRepository,
    },
}

#[derive(Serialize, Deserialize)]
enum Output {
    Review(DetachedRepository),
    Artifact(Artifact),
    Record(PackageRecord),
    Lua(Vec<LuaCheck>),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LuaCheck {
    target: String,
    valid: bool,
    error: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct Artifact {
    path: PathBuf,
    kind: String,
    sha256: String,
    size: u64,
    record: Option<PackageRecord>,
}

#[derive(Serialize, Deserialize)]
enum Message {
    Progress {
        stage: String,
        completed: u64,
        total: Option<u64>,
    },
    Done(Box<Output>),
    Failed(String),
}

impl Job {
    fn start(app: &tauri::AppHandle, id: String) -> Result<Self, String> {
        if id.len() != 36
            || !id
                .bytes()
                .all(|byte| byte.is_ascii_hexdigit() || byte == b'-')
        {
            return Err("Invalid operation ID".into());
        }
        let jobs = app.state::<Jobs>();
        let mut active = jobs.0.lock().map_err(|error| error.to_string())?;
        if active.is_some() {
            return Err("Ya hay una importación en curso.".into());
        }
        let state = Arc::new(AtomicU8::new(0));
        *active = Some(Active {
            id: id.clone(),
            state: state.clone(),
        });
        let job = Self {
            app: app.clone(),
            id,
            state,
        };
        job.progress("starting", 0, None);
        Ok(job)
    }

    fn check(&self) -> Result<(), String> {
        if self.state.load(Ordering::Acquire) == 1 {
            Err(CANCELLED.into())
        } else {
            Ok(())
        }
    }

    /// Cancellation and publication are mutually exclusive atomic transitions.
    fn commit(&self) -> Result<(), String> {
        begin_commit(&self.state)?;
        self.progress("saving", 0, None);
        Ok(())
    }

    fn progress(&self, stage: &str, completed: u64, total: Option<u64>) {
        let _ = self.app.emit(
            "mod-operation-progress",
            Progress {
                operation_id: self.id.clone(),
                stage: stage.to_owned(),
                completed,
                total,
                cancellable: self.state.load(Ordering::Acquire) == 0,
            },
        );
    }
}

impl Drop for Job {
    fn drop(&mut self) {
        if let Ok(mut active) = self.app.state::<Jobs>().0.lock()
            && active.as_ref().is_some_and(|value| value.id == self.id)
        {
            *active = None;
        }
    }
}

#[tauri::command]
pub fn cancel_mod_operation(app: tauri::AppHandle, operation_id: String) -> Result<bool, String> {
    let jobs = app.state::<Jobs>();
    let active = jobs.0.lock().map_err(|error| error.to_string())?;
    Ok(active
        .as_ref()
        .filter(|job| job.id == operation_id)
        .is_some_and(|job| request_cancellation(&job.state)))
}

struct ChildGuard(Child);
impl Drop for ChildGuard {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn worker(job: &Job, request: Request) -> Result<Output, String> {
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

fn session(app: &tauri::AppHandle) -> Result<TempDir, String> {
    let root = app
        .path()
        .app_data_dir()
        .map_err(|error| error.to_string())?
        .join("import-staging");
    fs::create_dir_all(&root).map_err(|error| error.to_string())?;
    tempfile::Builder::new()
        .prefix("job-")
        .tempdir_in(root)
        .map_err(|error| error.to_string())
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
    let review = repository.review.clone();
    job.commit()?;
    let old = app
        .state::<Pending>()
        .lock()
        .map_err(|error| error.to_string())?
        .replace(PendingReview {
            _directory: directory,
            repository,
        });
    drop(old);
    Ok(review)
}

pub fn import(
    app: tauri::AppHandle,
    id: String,
    token: String,
    game: Option<String>,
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
    // The worker rereads mod.yml; do not send the potentially large UI inventory.
    repository.review.files.clear();
    repository.review.icon = None;
    repository.review.previews.clear();
    repository.review.scripts.clear();
    repository.review.warnings.clear();
    let directory = session(&app)?;
    let Output::Artifact(artifact) = worker(
        &job,
        Request::Import {
            repository,
            directory: directory.path().to_owned(),
            game,
        },
    )?
    else {
        return Err("Unexpected worker result".into());
    };
    let result = publish(&app, &job, directory.path(), artifact)?;
    let old = app
        .state::<Pending>()
        .lock()
        .map_err(|error| error.to_string())?
        .take();
    drop(old);
    Ok(result)
}

pub fn download(
    app: tauri::AppHandle,
    id: String,
    url: String,
) -> Result<ExternalDownloadResponse, String> {
    let job = Job::start(&app, id)?;
    let directory = session(&app)?;
    let Output::Artifact(artifact) = worker(
        &job,
        Request::Download {
            url,
            directory: directory.path().to_owned(),
        },
    )?
    else {
        return Err("Unexpected worker result".into());
    };
    publish(&app, &job, directory.path(), artifact)
}

pub fn import_local(app: tauri::AppHandle, id: String, path: String) -> Result<ModSummary, String> {
    let job = Job::start(&app, id)?;
    let Output::Record(record) = worker(&job, Request::Verify { path })? else {
        return Err("Unexpected worker result".into());
    };
    let lock = app.state::<LibraryWrite>();
    let _guard = lock.lock().map_err(|error| error.to_string())?;
    job.commit()?;
    save_record(&app, record)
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

fn save_record(app: &tauri::AppHandle, record: PackageRecord) -> Result<ModSummary, String> {
    let mut summary = mod_summary_from_record(&record);
    let store = app_library_store(app)?;
    let mut library = store.load().map_err(|error| error.to_string())?;
    library
        .import_package(record.clone())
        .map_err(|error| error.to_string())?;
    summary.auto_profile_id =
        default_profile::prepare(&mut library, &record)?.map(|id| id.to_string());
    store.save(&library).map_err(|error| error.to_string())?;
    Ok(summary)
}

fn publish(
    app: &tauri::AppHandle,
    job: &Job,
    staging: &Path,
    artifact: Artifact,
) -> Result<ExternalDownloadResponse, String> {
    let path = artifact
        .path
        .canonicalize()
        .map_err(|error| error.to_string())?;
    if !path.starts_with(staging.canonicalize().map_err(|error| error.to_string())?) {
        return Err("Artifact escaped staging directory".into());
    }
    let verified = artifact.record.is_some();
    let destination = app
        .path()
        .app_data_dir()
        .map_err(|error| error.to_string())?
        .join(if verified { "packages" } else { "quarantine" });
    fs::create_dir_all(&destination).map_err(|error| error.to_string())?;
    let mut temporary = NamedTempFile::new_in(&destination).map_err(|error| error.to_string())?;
    let mut input = File::open(&path).map_err(|error| error.to_string())?;
    let mut buffer = [0; 256 * 1024];
    let mut completed = 0;
    let mut digest = Sha256::new();
    let mut last_report = Instant::now();
    job.progress("copying", 0, Some(artifact.size));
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
        completed += count as u64;
        if last_report.elapsed() > Duration::from_millis(100) {
            job.progress("copying", completed, Some(artifact.size));
            last_report = Instant::now();
        }
    }
    if completed != artifact.size {
        return Err("Artifact size changed".into());
    }
    if format!("{:x}", digest.finalize()) != artifact.sha256 {
        return Err("Artifact digest changed".into());
    }
    temporary
        .as_file()
        .sync_all()
        .map_err(|error| error.to_string())?;
    let extension = path
        .extension()
        .and_then(|value| value.to_str())
        .ok_or("Missing artifact extension")?;
    // Unique operation ID: never overwrite an existing or user-owned package.
    let target = destination.join(format!("{}-{}.{}", artifact.sha256, job.id, extension));
    let lock = app.state::<LibraryWrite>();
    let _guard = lock.lock().map_err(|error| error.to_string())?;
    job.commit()?;
    temporary
        .persist_noclobber(&target)
        .map_err(|error| error.to_string())?;
    let imported_mod = if let Some(mut record) = artifact.record {
        record.path = target.clone();
        match save_record(app, record) {
            Ok(summary) => Some(summary),
            Err(error) => {
                // Only the file created above; never delete prior library content.
                return match fs::remove_file(&target) {
                    Ok(()) => Err(error),
                    Err(cleanup) => Err(format!(
                        "{error}. Temporary package cleanup failed: {cleanup}"
                    )),
                };
            }
        }
    } else {
        None
    };
    Ok(ExternalDownloadResponse {
        kind: artifact.kind,
        state: if verified { "imported" } else { "quarantined" }.into(),
        path: display_path(&target),
        sha256: artifact.sha256,
        size: artifact.size,
        reused: false,
        verified,
        imported_mod,
    })
}

fn write_message(message: &Message) -> io::Result<()> {
    let mut stdout = io::stdout().lock();
    serde_json::to_writer(&mut stdout, message)?;
    stdout.write_all(b"\n")?;
    stdout.flush()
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
            Request::Import {
                repository,
                directory,
                game,
            } => {
                let imported = repository
                    .finish(&directory, game.as_deref(), &progress)
                    .map_err(|error| error.to_string())?;
                let record = verify(display_path(&imported.package_path))?;
                Ok(Output::Artifact(Artifact {
                    path: imported.package_path,
                    kind: "git-repository".into(),
                    sha256: imported.package_sha256,
                    size: imported.package_size,
                    record: Some(record),
                }))
            }
            Request::Download { url, directory } => {
                progress("connecting", 0, None);
                let downloaded = download_with_progress(&url, &directory, &|current, total| {
                    progress("downloading", current, total)
                })
                .map_err(|error| error.to_string())?;
                let record = if downloaded.kind == SourceKind::Khmod {
                    Some(verify(display_path(&downloaded.path))?)
                } else {
                    None
                };
                Ok(Output::Artifact(Artifact {
                    path: downloaded.path,
                    kind: downloaded.kind.as_str().into(),
                    sha256: downloaded.sha256,
                    size: downloaded.size,
                    record,
                }))
            }
            Request::Verify { path } => Ok(Output::Record(verify(path)?)),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepted_cancellation_prevents_publication() {
        let state = AtomicU8::new(0);
        assert!(request_cancellation(&state));
        assert!(request_cancellation(&state)); // idempotent while cleaning up
        assert_eq!(begin_commit(&state), Err(CANCELLED.into()));
    }

    #[test]
    fn publication_is_not_reported_as_cancelled() {
        let state = AtomicU8::new(0);
        begin_commit(&state).unwrap();
        assert!(!request_cancellation(&state));
        assert_eq!(state.load(Ordering::Acquire), 2);
    }

    #[test]
    fn cancellation_commit_race_has_exactly_one_winner() {
        for _ in 0..100 {
            let state = Arc::new(AtomicU8::new(0));
            let cancel_state = state.clone();
            let cancel = std::thread::spawn(move || request_cancellation(&cancel_state));
            let committed = begin_commit(&state).is_ok();
            let cancelled = cancel.join().unwrap();
            assert_ne!(committed, cancelled);
        }
    }
}
