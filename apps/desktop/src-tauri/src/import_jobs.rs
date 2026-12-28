//! Killable, hidden helper processes. Helpers never write the library or game.
use super::*;
use moogle_repository_import::{
    DetachedRepository, inspect_legacy_archive_with_progress, inspect_repository_with_progress,
};
use moogle_source_download::download_with_progress;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::process::{Child, Command, Stdio};
use std::sync::{
    Arc,
    atomic::{AtomicU8, Ordering},
    mpsc,
};
use std::time::{Duration, Instant, SystemTime};
use tauri::Emitter;
use tempfile::{NamedTempFile, TempDir};

const CANCELLED: &str = "operation_cancelled";
const MAX_MESSAGE: u64 = 32 * 1024 * 1024;
const WORKER_ARGUMENT: &str = "--moogle-import-worker";
const MAX_DEPENDENCY_REPOSITORIES: usize = 64;
const MAX_DEPENDENCY_DEPTH: usize = 16;
const STALE_STAGING_AGE: Duration = Duration::from_secs(24 * 60 * 60);

type RepositoryLoader<'a> = dyn Fn(&str, &Path) -> Result<DetachedRepository, String> + 'a;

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
    kind: String,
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
    InspectArchive {
        path: PathBuf,
        directory: PathBuf,
    },
    InspectArchiveUrl {
        url: String,
        directory: PathBuf,
    },
    InspectPak {
        path: PathBuf,
    },
    ImportPak {
        path: PathBuf,
        expected_sha256: String,
        directory: PathBuf,
        game: String,
    },
    Import {
        repository: DetachedRepository,
        directory: PathBuf,
        game: Option<String>,
        kind: String,
    },
    Download {
        url: String,
        directory: PathBuf,
        game: Option<String>,
    },
    ImportLocal {
        path: PathBuf,
        directory: PathBuf,
    },
    Lua {
        repository: DetachedRepository,
    },
}

#[derive(Serialize, Deserialize)]
enum Output {
    Review(DetachedRepository),
    PakReview(crate::unreal_pak_package::PakSourceReview),
    Artifact(Artifact),
    Artifacts(Vec<Artifact>),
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

fn is_owned_staging_name(name: &str) -> bool {
    name.len() == 10
        && name.starts_with("job-")
        && name[4..].bytes().all(|byte| byte.is_ascii_alphanumeric())
}

/// Work folder of one profile preparation. Closing Windows or a crash halfway leaves it behind
/// with several gigabytes inside.
fn is_owned_install_staging_name(name: &str) -> bool {
    name.strip_prefix("moogle-")
        .and_then(|rest| rest.rsplit_once("-stage-"))
        .is_some_and(|(game, suffix)| {
            !game.is_empty()
                && suffix.len() == 6
                && suffix.bytes().all(|byte| byte.is_ascii_alphanumeric())
        })
}

fn cleanup_stale_staging_root(
    root: &Path,
    now: SystemTime,
    is_owned: fn(&str) -> bool,
) -> Result<usize, String> {
    let metadata = match fs::symlink_metadata(root) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(0),
        Err(error) => return Err(error.to_string()),
    };
    if !metadata.is_dir() || metadata.file_type().is_symlink() {
        return Err("Import staging root is not a regular directory".into());
    }
    let canonical_root = root.canonicalize().map_err(|error| error.to_string())?;

    let mut removed = 0;
    for entry in fs::read_dir(root).map_err(|error| error.to_string())? {
        let entry = entry.map_err(|error| error.to_string())?;
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        if !is_owned(name) {
            continue;
        }
        let path = entry.path();
        let metadata = fs::symlink_metadata(&path).map_err(|error| error.to_string())?;
        if !metadata.is_dir() || metadata.file_type().is_symlink() {
            continue;
        }
        let canonical_path = path.canonicalize().map_err(|error| error.to_string())?;
        if canonical_path.parent() != Some(canonical_root.as_path()) {
            continue;
        }
        let modified = metadata.modified().map_err(|error| error.to_string())?;
        if now.duration_since(modified).unwrap_or_default() < STALE_STAGING_AGE {
            continue;
        }
        fs::remove_dir_all(&path).map_err(|error| error.to_string())?;
        removed += 1;
    }
    Ok(removed)
}

pub fn cleanup_stale_staging(app: &tauri::AppHandle) -> Result<usize, String> {
    let now = SystemTime::now();
    let imports = app
        .path()
        .app_data_dir()
        .map_err(|error| error.to_string())?
        .join("import-staging");
    let installs = app
        .path()
        .app_cache_dir()
        .map_err(|error| error.to_string())?
        .join("pc-hd-staging");
    let imports = cleanup_stale_staging_root(&imports, now, is_owned_staging_name);
    let installs = cleanup_stale_staging_root(&installs, now, is_owned_install_staging_name);
    Ok(imports? + installs?)
}

fn retain_review(
    app: &tauri::AppHandle,
    job: &Job,
    directory: TempDir,
    repository: DetachedRepository,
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
    retain_review(&app, &job, directory, repository, "git-repository")
}

pub fn inspect_archive(
    app: tauri::AppHandle,
    id: String,
    path: String,
) -> Result<RepositoryReview, String> {
    let path = PathBuf::from(path);
    if !path.is_absolute() || !is_legacy_archive_path(&path) {
        return Err("Select an absolute ZIP or KHPCPatchManager archive path.".into());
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
    retain_review(&app, &job, directory, repository, "legacy-archive")
}

fn is_legacy_archive_path(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            matches!(
                extension.to_ascii_lowercase().as_str(),
                "zip" | "kh1pcpatch" | "kh2pcpatch" | "compcpatch" | "bbspcpatch" | "dddpcpatch"
            )
        })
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
    retain_review(&app, &job, directory, repository, "legacy-archive")
}

pub fn inspect_pak(
    app: tauri::AppHandle,
    id: String,
    path: String,
) -> Result<crate::unreal_pak_package::PakSourceReview, String> {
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
    let kind = app
        .state::<Pending>()
        .lock()
        .map_err(|error| error.to_string())?
        .as_ref()
        .filter(|pending| pending.repository.review.token == token)
        .map(|pending| pending.kind.clone())
        .ok_or("This review is no longer available. Review the source again.")?;
    // The worker rereads mod.yml; do not send the potentially large UI inventory.
    repository.review.files.clear();
    repository.review.icon = None;
    repository.review.previews.clear();
    repository.review.scripts.clear();
    repository.review.warnings.clear();
    let directory = session(&app)?;
    let Output::Artifacts(artifacts) = worker(
        &job,
        Request::Import {
            repository,
            directory: directory.path().to_owned(),
            game,
            kind,
        },
    )?
    else {
        return Err("Unexpected worker result".into());
    };
    let result = publish_many(&app, &job, directory.path(), artifacts)?;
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

fn repository_key(url: &str) -> String {
    url.trim()
        .trim_end_matches('/')
        .trim_end_matches(".git")
        .to_ascii_lowercase()
}

struct DependencyGraph<'a> {
    checkouts: &'a Path,
    artifacts: &'a Path,
    game: &'a str,
    progress: &'a dyn Fn(&str, u64, Option<u64>),
    verify: &'a dyn Fn(String) -> Result<PackageRecord, String>,
    load: &'a RepositoryLoader<'a>,
    visiting: BTreeSet<String>,
    completed: BTreeMap<String, String>,
    dependency_count: usize,
    output: Vec<Artifact>,
    root_kind: &'a str,
}

impl DependencyGraph<'_> {
    fn visit(
        &mut self,
        repository: DetachedRepository,
        expected_id: Option<&str>,
        depth: usize,
        is_root: bool,
    ) -> Result<(), String> {
        if depth > MAX_DEPENDENCY_DEPTH {
            return Err(format!(
                "Repository dependency depth exceeds the safe limit of {MAX_DEPENDENCY_DEPTH}."
            ));
        }
        let key = repository_key(&repository.url);
        if let Some(actual) = self.completed.get(&key) {
            if expected_id.is_some_and(|expected| expected != actual) {
                return Err(
                    "A dependency repository resolved to an unexpected mod identity.".into(),
                );
            }
            return Ok(());
        }
        if !self.visiting.insert(key.clone()) {
            return Err(format!(
                "Repository dependency cycle detected at {}.",
                repository.url
            ));
        }
        if !is_root {
            self.dependency_count += 1;
            if self.dependency_count > MAX_DEPENDENCY_REPOSITORIES {
                return Err(format!(
                    "Repository dependency count exceeds the safe limit of {MAX_DEPENDENCY_REPOSITORIES}."
                ));
            }
        }

        let imported = repository
            .finish(self.artifacts, Some(self.game), self.progress)
            .map_err(|error| error.to_string())?;
        let record = (self.verify)(display_path(&imported.package_path))?;
        let actual_id = record.key.mod_id.to_string();
        if expected_id.is_some_and(|expected| expected != actual_id) {
            return Err(format!(
                "Downloaded dependency identity mismatch: expected {}, received {}.",
                expected_id.unwrap_or_default(),
                actual_id
            ));
        }
        if repository.review.dependencies.len() != record.dependencies.len() {
            return Err(
                "Dependency metadata changed while translating the reviewed repository.".into(),
            );
        }
        let dependencies = repository
            .review
            .dependencies
            .iter()
            .cloned()
            .zip(
                record
                    .dependencies
                    .iter()
                    .map(|dependency| dependency.mod_id.to_string()),
            )
            .collect::<Vec<_>>();
        for (dependency, dependency_id) in dependencies {
            let dependency_key = repository_key(&dependency.url);
            if let Some(actual) = self.completed.get(&dependency_key) {
                if actual != &dependency_id {
                    return Err(
                        "A shared dependency resolved to inconsistent mod identities.".into(),
                    );
                }
                continue;
            }
            if self.visiting.contains(&dependency_key) {
                return Err(format!(
                    "Repository dependency cycle detected at {}.",
                    dependency.url
                ));
            }
            (self.progress)("dependencies", self.dependency_count as u64, None);
            let dependency_repository =
                (self.load)(&dependency.url, self.checkouts).map_err(|error| {
                    format!(
                        "Could not review dependency {} ({}): {error}",
                        dependency.name, dependency.url
                    )
                })?;
            self.visit(
                dependency_repository,
                Some(&dependency_id),
                depth + 1,
                false,
            )?;
        }

        self.visiting.remove(&key);
        self.completed.insert(key, actual_id);
        self.output.push(Artifact {
            path: imported.package_path,
            kind: if is_root {
                self.root_kind.to_owned()
            } else {
                "git-repository".into()
            },
            sha256: imported.package_sha256,
            size: imported.package_size,
            record: Some(record),
        });
        Ok(())
    }
}

fn import_repository_graph(
    repository: DetachedRepository,
    directory: &Path,
    selected_game: Option<String>,
    progress: &dyn Fn(&str, u64, Option<u64>),
    verify: &dyn Fn(String) -> Result<PackageRecord, String>,
    kind: &str,
) -> Result<Vec<Artifact>, String> {
    let load = |url: &str, directory: &Path| -> Result<DetachedRepository, String> {
        inspect_repository_with_progress(url, directory, progress)
            .map(|repository| repository.detach())
            .map_err(|error| error.to_string())
    };
    import_repository_graph_with(
        repository,
        directory,
        selected_game,
        progress,
        verify,
        &load,
        kind,
    )
}

fn import_repository_graph_with(
    repository: DetachedRepository,
    directory: &Path,
    selected_game: Option<String>,
    progress: &dyn Fn(&str, u64, Option<u64>),
    verify: &dyn Fn(String) -> Result<PackageRecord, String>,
    load: &RepositoryLoader<'_>,
    root_kind: &str,
) -> Result<Vec<Artifact>, String> {
    let game = selected_game
        .or_else(|| repository.review.detected_game.clone())
        .ok_or("Select the target game before importing this repository.")?;
    let checkouts = directory.join("dependencies");
    let artifacts = directory.join("artifacts");
    fs::create_dir_all(&checkouts).map_err(|error| error.to_string())?;
    fs::create_dir_all(&artifacts).map_err(|error| error.to_string())?;
    let mut graph = DependencyGraph {
        checkouts: &checkouts,
        artifacts: &artifacts,
        game: &game,
        progress,
        verify,
        load,
        visiting: BTreeSet::new(),
        completed: BTreeMap::new(),
        dependency_count: 0,
        output: Vec::new(),
        root_kind,
    };
    graph.visit(repository, None, 0, true)?;
    Ok(graph.output)
}

/// Copies a user-selected package into staging and verifies that copy, so the
/// library never depends on a file the user may move, change or delete.
fn stage_local_package(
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

fn publish(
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

fn publish_many(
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
                default_profile::prepare(&mut library, record)?.map(|id| id.to_string());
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
        package_copies::remove_unused(&destination, &library, &replaced);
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
                    crate::unreal_pak_package::inspect_source(&path, &|current, total| {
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
                let wrapped = crate::unreal_pak_package::wrap_local(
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
                        let wrapped = crate::unreal_pak_package::wrap(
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

#[cfg(test)]
mod tests {
    use super::*;
    use moogle_repository_import::{RepositoryDependencyReview, RepositoryReview};

    #[test]
    fn stale_staging_cleanup_is_scoped_to_owned_old_directories() {
        let root = tempfile::tempdir().unwrap();
        let old = root.path().join("job-Ab12cd");
        let unrelated = root.path().join("repository-cache");
        fs::create_dir_all(&old).unwrap();
        fs::create_dir_all(&unrelated).unwrap();
        fs::write(old.join("payload.bin"), b"old").unwrap();

        let after_retention = SystemTime::now() + STALE_STAGING_AGE + Duration::from_secs(1);

        assert_eq!(
            cleanup_stale_staging_root(root.path(), after_retention, is_owned_staging_name)
                .unwrap(),
            1
        );
        assert!(!old.exists());
        assert!(unrelated.exists());
    }

    #[test]
    fn stale_staging_cleanup_preserves_recent_jobs() {
        let root = tempfile::tempdir().unwrap();
        let recent = root.path().join("job-Ef34gh");
        fs::create_dir_all(&recent).unwrap();
        fs::write(recent.join("payload.bin"), b"recent").unwrap();

        assert_eq!(
            cleanup_stale_staging_root(root.path(), SystemTime::now(), is_owned_staging_name)
                .unwrap(),
            0
        );
        assert!(recent.exists());
    }

    #[test]
    fn an_interrupted_preparation_does_not_keep_its_work_folder_forever() {
        let root = tempfile::tempdir().unwrap();
        let interrupted = root.path().join("moogle-kh2-final-mix-stage-OAWWdc");
        let runtime_cache = root.path().join("runtime-cache");
        fs::create_dir_all(&interrupted).unwrap();
        fs::create_dir_all(&runtime_cache).unwrap();
        fs::write(interrupted.join("5.pkg"), b"rebuilt package").unwrap();
        let clean = |now| {
            cleanup_stale_staging_root(root.path(), now, is_owned_install_staging_name).unwrap()
        };

        assert_eq!(clean(SystemTime::now()), 0);
        assert!(interrupted.exists());
        assert_eq!(
            clean(SystemTime::now() + STALE_STAGING_AGE + Duration::from_secs(1)),
            1
        );
        assert!(!interrupted.exists());
        assert!(runtime_cache.exists());
        for name in [
            "moogle--stage-Ab12cd",
            "moogle-kh2-stage-short",
            "kh2-stage-Ab12cd",
        ] {
            assert!(!is_owned_install_staging_name(name), "accepted {name}");
        }
    }

    #[test]
    fn staging_cleanup_rejects_non_owned_names() {
        for name in [
            "job-short",
            "job-abcdefg",
            "job-abc_de",
            "other-Ab12cd",
            "JOB-Ab12cd",
        ] {
            assert!(!is_owned_staging_name(name), "accepted {name}");
        }
        assert!(is_owned_staging_name("job-Ab12cd"));
    }

    fn write_repository(root: &Path, dependencies: &[&str]) {
        fs::create_dir_all(root).unwrap();
        fs::write(root.join("source.bin"), b"fixture").unwrap();
        let dependencies = if dependencies.is_empty() {
            String::new()
        } else {
            format!(
                "dependencies:\n{}",
                dependencies
                    .iter()
                    .map(|name| format!("- name: {name}\n"))
                    .collect::<String>()
            )
        };
        fs::write(
            root.join("mod.yml"),
            format!(
                "title: Dependency fixture\ngame: kh2\n{dependencies}assets:\n- name: remastered/example.bin\n  method: copy\n  source:\n  - name: source.bin\n"
            ),
        )
        .unwrap();
    }

    fn detached_repository(
        checkout: &Path,
        name: &str,
        dependencies: &[&str],
    ) -> DetachedRepository {
        DetachedRepository {
            checkout: checkout.to_owned(),
            url: format!("https://github.com/{name}"),
            commit: "0123456789abcdef0123456789abcdef01234567".into(),
            review: RepositoryReview {
                token: name.replace('/', "-"),
                title: "Dependency fixture".into(),
                author: None,
                description: None,
                icon: None,
                previews: Vec::new(),
                declared_game: Some("kh2".into()),
                detected_game: Some("kh2-final-mix".into()),
                is_collection: false,
                supported_games: Vec::new(),
                importable_games: Vec::new(),
                disabled_optional_assets: 0,
                commit: "0123456789abcdef0123456789abcdef01234567".into(),
                warnings: Vec::new(),
                dependencies: dependencies
                    .iter()
                    .map(|dependency| RepositoryDependencyReview {
                        name: (*dependency).into(),
                        url: format!("https://github.com/{dependency}"),
                    })
                    .collect(),
                can_import: true,
                scripts: Vec::new(),
                scripts_truncated: false,
                files: vec!["remastered/example.bin".into()],
            },
        }
    }

    fn verify_fixture(path: String) -> Result<PackageRecord, String> {
        let (_, package) = open_local_package(path)?;
        package.verify_all().map_err(|error| error.to_string())?;
        Ok(package_record(&package))
    }

    #[test]
    fn local_packages_are_verified_from_a_copy_independent_of_the_original() {
        let temp = tempfile::tempdir().unwrap();
        let checkout = temp.path().join("checkout");
        write_repository(&checkout, &[]);
        let original = detached_repository(&checkout, "owner/local", &[])
            .finish(&temp.path().join("downloads"), None, &|_, _, _| {})
            .unwrap()
            .package_path;
        let bytes = fs::read(&original).unwrap();
        let staging = temp.path().join("staging");
        fs::create_dir(&staging).unwrap();

        let artifact =
            stage_local_package(&original, &staging, &|_, _, _| {}, &verify_fixture).unwrap();

        assert_eq!(fs::read(&original).unwrap(), bytes);
        fs::remove_file(&original).unwrap();
        assert!(artifact.path.starts_with(&staging));
        assert_eq!(fs::read(&artifact.path).unwrap(), bytes);
        assert_eq!(artifact.size, bytes.len() as u64);
        assert_eq!(artifact.sha256, format!("{:x}", Sha256::digest(&bytes)));
        let record = artifact.record.unwrap();
        assert_eq!(record.path, artifact.path.canonicalize().unwrap());
        verify_fixture(display_path(&record.path)).unwrap();
    }

    #[test]
    fn damaged_local_packages_are_rejected_before_they_are_copied() {
        let temp = tempfile::tempdir().unwrap();
        let original = temp.path().join("broken.khmod");
        fs::write(&original, b"not a package").unwrap();
        let staging = temp.path().join("staging");
        fs::create_dir(&staging).unwrap();
        assert!(stage_local_package(&original, &staging, &|_, _, _| {}, &verify_fixture).is_err());
        assert_eq!(fs::read_dir(&staging).unwrap().count(), 0);
    }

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

    #[test]
    fn dependency_graph_is_verified_in_dependency_first_order_without_network() {
        let temp = tempfile::tempdir().unwrap();
        let root_checkout = temp.path().join("root");
        let child_checkout = temp.path().join("child");
        write_repository(&root_checkout, &["owner/child"]);
        write_repository(&child_checkout, &[]);
        let load = |url: &str, _: &Path| -> Result<DetachedRepository, String> {
            if url == "https://github.com/owner/child" {
                Ok(detached_repository(&child_checkout, "owner/child", &[]))
            } else {
                Err(format!("unexpected dependency URL: {url}"))
            }
        };
        let artifacts = import_repository_graph_with(
            detached_repository(&root_checkout, "owner/root", &["owner/child"]),
            &temp.path().join("staging"),
            None,
            &|_, _, _| {},
            &verify_fixture,
            &load,
            "legacy-archive",
        )
        .unwrap();
        assert_eq!(artifacts.len(), 2);
        assert_eq!(artifacts[0].kind, "git-repository");
        assert_eq!(artifacts[1].kind, "legacy-archive");
        assert_eq!(
            artifacts[0].record.as_ref().unwrap().key.mod_id.as_str(),
            "external.github.com.owner.child.kh2-final-mix"
        );
        assert_eq!(
            artifacts[1].record.as_ref().unwrap().key.mod_id.as_str(),
            "external.github.com.owner.root.kh2-final-mix"
        );
    }

    #[test]
    fn dependency_cycle_fails_before_any_artifact_can_be_published() {
        let temp = tempfile::tempdir().unwrap();
        let root_checkout = temp.path().join("root");
        let child_checkout = temp.path().join("child");
        write_repository(&root_checkout, &["owner/child"]);
        write_repository(&child_checkout, &["owner/root"]);
        let load = |url: &str, _: &Path| -> Result<DetachedRepository, String> {
            match url {
                "https://github.com/owner/child" => Ok(detached_repository(
                    &child_checkout,
                    "owner/child",
                    &["owner/root"],
                )),
                _ => Err(format!("unexpected dependency URL: {url}")),
            }
        };
        let result = import_repository_graph_with(
            detached_repository(&root_checkout, "owner/root", &["owner/child"]),
            &temp.path().join("staging"),
            None,
            &|_, _, _| {},
            &verify_fixture,
            &load,
            "git-repository",
        );
        let error = match result {
            Err(error) => error,
            Ok(_) => panic!("cyclic dependency graph was accepted"),
        };
        assert!(error.contains("dependency cycle"));
    }
}
