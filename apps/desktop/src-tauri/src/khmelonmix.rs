//! Optional KHMelonMix integration with pinned downloads and durable rollback.
use super::{display_path, pinned_download, profile_install};
use moogle_domain::{Digest, InstallPath, InstallationId, PatchPlan, TransactionId};
use moogle_external_tools::khmelonmix as tool;
use moogle_installation_pc::validate_product_root;
use moogle_transaction::{
    FileInstaller, InstallControl, InstallEvent, StagedBuild, StagedChange, TransactionState,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};
use std::{
    collections::BTreeMap,
    fs::File,
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
};
use tauri::Manager;

type Result<T> = std::result::Result<T, String>;
const PRODUCT: &str = "kh-1.5-2.5";
const TARGET: &str = "melon/MelonMix.exe";
const MAX_CONFIG_BYTES: u64 = 128 * 1024;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    supported: bool,
    version: String,
    installation_root: String,
    executable_path: String,
    installed: bool,
    managed: bool,
    needs_replacement_confirmation: bool,
    rom_directory: Option<String>,
    days_available: bool,
    recoded_available: bool,
    issue: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    operation_id: String,
    phase: String,
    completed: u64,
    total: u64,
    cancellable: bool,
}

struct Job {
    cancel: AtomicBool,
    progress: Mutex<Progress>,
}

#[derive(Default)]
pub struct Jobs(Mutex<Option<Arc<Job>>>);

impl Jobs {
    pub fn busy(&self) -> bool {
        self.0.lock().map_or(true, |slot| slot.is_some())
    }
}

impl Job {
    fn report(&self, phase: &str, completed: u64, total: u64) -> bool {
        if let Ok(mut progress) = self.progress.lock() {
            progress.phase = phase.into();
            progress.completed = completed;
            progress.total = total;
            progress.cancellable = phase != "restoring";
        }
        !self.cancel.load(Ordering::Acquire)
    }

    fn event(&self, event: InstallEvent) -> InstallControl {
        let keep_running = match event {
            InstallEvent::Bytes {
                phase,
                completed,
                total,
                ..
            } => self.report(phase, completed, total),
            InstallEvent::State(TransactionState::RollingBack)
            | InstallEvent::BeforeRestore(_)
            | InstallEvent::AfterRestore(_) => self.report("restoring", 0, 0),
            InstallEvent::State(state) => {
                self.report(&format!("{state:?}").to_ascii_lowercase(), 0, 0)
            }
            InstallEvent::BeforeReplace(_) | InstallEvent::AfterReplace(_) => {
                self.report("committing", 0, 0)
            }
        };
        if keep_running {
            InstallControl::Continue
        } else {
            InstallControl::Cancel
        }
    }
}

struct Running(tauri::AppHandle);

impl Drop for Running {
    fn drop(&mut self) {
        if let Ok(mut slot) = self.0.state::<Jobs>().0.lock() {
            *slot = None;
        }
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Config {
    #[serde(default = "schema_version")]
    schema_version: u32,
    #[serde(default)]
    rom_directories: BTreeMap<String, String>,
}

const fn schema_version() -> u32 {
    1
}

fn config_path(app: &tauri::AppHandle) -> Result<PathBuf> {
    Ok(app
        .path()
        .app_data_dir()
        .map_err(|error| error.to_string())?
        .join("khmelonmix.json"))
}

fn load_config(app: &tauri::AppHandle) -> Result<Config> {
    let path = config_path(app)?;
    let metadata = match std::fs::symlink_metadata(&path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(Config {
                schema_version: schema_version(),
                ..Config::default()
            });
        }
        Err(error) => return Err(error.to_string()),
    };
    if !metadata.is_file() || metadata.file_type().is_symlink() || metadata.len() > MAX_CONFIG_BYTES
    {
        return Err("Invalid KHMelonMix configuration file".into());
    }
    let mut bytes = Vec::with_capacity(metadata.len() as usize);
    File::open(path)
        .map_err(|error| error.to_string())?
        .take(MAX_CONFIG_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;
    let config: Config = serde_json::from_slice(&bytes).map_err(|error| error.to_string())?;
    if config.schema_version != schema_version() {
        return Err("Unsupported KHMelonMix configuration version".into());
    }
    Ok(config)
}

fn save_config(app: &tauri::AppHandle, config: &Config) -> Result<()> {
    let path = config_path(app)?;
    let parent = path.parent().ok_or("Invalid application data path")?;
    std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    let mut temporary =
        tempfile::NamedTempFile::new_in(parent).map_err(|error| error.to_string())?;
    serde_json::to_writer(&mut temporary, config).map_err(|error| error.to_string())?;
    temporary.flush().map_err(|error| error.to_string())?;
    temporary
        .as_file()
        .sync_all()
        .map_err(|error| error.to_string())?;
    temporary.persist(path).map_err(|error| error.to_string())?;
    Ok(())
}

fn collection_root(root: &Path) -> Result<PathBuf> {
    let report = validate_product_root(PRODUCT, root).map_err(|error| error.to_string())?;
    if !report.is_valid() {
        return Err("The KINGDOM HEARTS HD 1.5+2.5 installation is not valid".into());
    }
    Ok(report.root)
}

fn image_root(root: &Path) -> Result<PathBuf> {
    let image = collection_root(root)?.join("Image");
    let metadata = std::fs::symlink_metadata(&image).map_err(|error| error.to_string())?;
    if !metadata.is_dir() || metadata.file_type().is_symlink() {
        return Err("The collection Image directory is not a regular directory".into());
    }
    image.canonicalize().map_err(|error| error.to_string())
}

fn tool_executable(image: &Path) -> Result<PathBuf> {
    let directory = image.join("melon");
    match std::fs::symlink_metadata(&directory) {
        Ok(metadata) if !metadata.is_dir() || metadata.file_type().is_symlink() => {
            return Err("Image/melon is not a regular directory".into());
        }
        Ok(_) => (),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => (),
        Err(error) => return Err(error.to_string()),
    }
    let executable = directory.join(tool::EXECUTABLE_NAME);
    if executable.try_exists().map_err(|error| error.to_string())? {
        let canonical = executable
            .canonicalize()
            .map_err(|error| error.to_string())?;
        if !canonical.starts_with(image) {
            return Err("The KHMelonMix executable resolves outside the collection".into());
        }
    }
    Ok(executable)
}

fn digest_file(path: &Path, maximum: u64) -> Result<Digest> {
    let metadata = std::fs::symlink_metadata(path).map_err(|error| error.to_string())?;
    if !metadata.is_file() || metadata.file_type().is_symlink() || metadata.len() > maximum {
        return Err(format!("Unsafe or oversized file: {}", path.display()));
    }
    let mut file = File::open(path).map_err(|error| error.to_string())?;
    let mut hasher = Sha256::new();
    let mut buffer = [0_u8; 64 * 1024];
    let mut total = 0_u64;
    loop {
        let count = file.read(&mut buffer).map_err(|error| error.to_string())?;
        if count == 0 {
            break;
        }
        total = total
            .checked_add(count as u64)
            .ok_or("File size overflow")?;
        if total > maximum {
            return Err(format!("Oversized file: {}", path.display()));
        }
        hasher.update(&buffer[..count]);
    }
    Ok(Digest::new(hasher.finalize().into()))
}

fn status(app: &tauri::AppHandle, root: &Path) -> Result<Status> {
    let collection = collection_root(root)?;
    let image = image_root(&collection)?;
    let executable = tool_executable(&image)?;
    let executable_metadata = std::fs::symlink_metadata(&executable).ok();
    let executable_digest = executable_metadata
        .as_ref()
        .filter(|metadata| {
            metadata.is_file()
                && !metadata.file_type().is_symlink()
                && metadata.len() == tool::WINDOWS_X86_64_EXECUTABLE_SIZE as u64
        })
        .map(|_| digest_file(&executable, tool::WINDOWS_X86_64_EXECUTABLE_SIZE as u64))
        .transpose()?;
    let expected: Digest = tool::WINDOWS_X86_64_EXECUTABLE_SHA256
        .parse()
        .map_err(|error| format!("Invalid embedded release digest: {error}"))?;
    let installed = executable_digest == Some(expected);

    let mut managed = false;
    let mut issue = None;
    if let Some(installer) =
        FileInstaller::open_existing(&image).map_err(|error| error.to_string())?
    {
        for transaction in installer
            .transactions()
            .map_err(|error| error.to_string())?
        {
            let targets_tool = transaction
                .entries
                .iter()
                .any(|entry| entry.destination.as_path() == Path::new(TARGET));
            if targets_tool && transaction.state() == TransactionState::Committed {
                managed = true;
            } else if targets_tool && transaction.state() != TransactionState::RolledBack {
                issue = Some("An interrupted KHMelonMix operation must be recovered".into());
            }
        }
    }

    let config = load_config(app)?;
    let key = display_path(&collection);
    let configured = config.rom_directories.get(&key).map(PathBuf::from);
    let inspected = configured
        .as_deref()
        .map(tool::inspect_rom_directory)
        .transpose();
    let (rom_directory, days_available, recoded_available) = match inspected {
        Ok(Some(roms)) => (
            Some(display_path(&roms.path)),
            roms.days.is_some(),
            roms.recoded.is_some(),
        ),
        Ok(None) => (None, false, false),
        Err(error) => {
            issue.get_or_insert_with(|| error.to_string());
            (configured.as_deref().map(display_path), false, false)
        }
    };

    if executable_metadata.is_some() && !installed && issue.is_none() {
        issue = Some("A different file already exists at Image/melon/MelonMix.exe".into());
    }
    Ok(Status {
        supported: cfg!(all(target_os = "windows", target_arch = "x86_64")),
        version: tool::VERSION.into(),
        installation_root: display_path(&collection),
        executable_path: display_path(&executable),
        installed,
        managed,
        needs_replacement_confirmation: executable_metadata.is_some() && !managed && !installed,
        rom_directory,
        days_available,
        recoded_available,
        issue,
    })
}

#[tauri::command]
pub async fn khmelonmix_status(app: tauri::AppHandle, root: String) -> Result<Status> {
    tauri::async_runtime::spawn_blocking(move || status(&app, Path::new(&root)))
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn set_khmelonmix_rom_directory(
    app: tauri::AppHandle,
    root: String,
    directory: String,
) -> Result<Status> {
    tauri::async_runtime::spawn_blocking(move || {
        let collection = collection_root(Path::new(&root))?;
        let roms = tool::inspect_rom_directory(Path::new(&directory))
            .map_err(|error| error.to_string())?;
        if roms.days.is_none() && roms.recoded.is_none() {
            return Err("The selected directory contains neither days.nds nor recoded.nds".into());
        }
        let mut config = load_config(&app)?;
        config
            .rom_directories
            .insert(display_path(&collection), display_path(&roms.path));
        save_config(&app, &config)?;
        status(&app, &collection)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub fn khmelonmix_progress(jobs: tauri::State<'_, Jobs>) -> Result<Option<Progress>> {
    let slot = jobs.0.lock().map_err(|error| error.to_string())?;
    slot.as_ref()
        .map(|job| {
            job.progress
                .lock()
                .map(|progress| progress.clone())
                .map_err(|error| error.to_string())
        })
        .transpose()
}

#[tauri::command]
pub fn cancel_khmelonmix_operation(
    jobs: tauri::State<'_, Jobs>,
    operation_id: String,
) -> Result<()> {
    let slot = jobs.0.lock().map_err(|error| error.to_string())?;
    let job = slot.as_ref().ok_or("No KHMelonMix operation is running")?;
    let progress = job.progress.lock().map_err(|error| error.to_string())?;
    if progress.operation_id != operation_id {
        return Err("Operation changed".into());
    }
    if !progress.cancellable {
        return Err("Restoration must finish before closing".into());
    }
    job.cancel.store(true, Ordering::Release);
    Ok(())
}

fn start_job(app: &tauri::AppHandle, operation_id: String, phase: &str) -> Result<Arc<Job>> {
    operation_id
        .parse::<TransactionId>()
        .map_err(|error| error.to_string())?;
    if app.state::<profile_install::Jobs>().busy() {
        return Err("A profile installation is already running".into());
    }
    let job = Arc::new(Job {
        cancel: AtomicBool::new(false),
        progress: Mutex::new(Progress {
            operation_id,
            phase: phase.into(),
            completed: 0,
            total: 0,
            cancellable: true,
        }),
    });
    let jobs = app.state::<Jobs>();
    let mut slot = jobs.0.lock().map_err(|error| error.to_string())?;
    if slot.is_some() {
        return Err("A KHMelonMix operation is already running".into());
    }
    *slot = Some(job.clone());
    Ok(job)
}

#[tauri::command]
pub async fn install_khmelonmix(
    app: tauri::AppHandle,
    root: String,
    confirmed_replacement: bool,
    operation_id: String,
) -> Result<Status> {
    if !cfg!(all(target_os = "windows", target_arch = "x86_64")) {
        return Err("KHMelonMix installation is currently supported only on Windows x86-64".into());
    }
    let job = start_job(&app, operation_id, "checking")?;
    let running = Running(app.clone());
    tauri::async_runtime::spawn_blocking(move || {
        let _running = running;
        let collection = collection_root(Path::new(&root))?;
        profile_install::require_stopped_clients()?;
        let steam = moogle_store_steam::ensure_installation_idle(&collection)?;
        let image = image_root(&collection)?;
        recover_incomplete(&image, &job)?;

        let target = tool_executable(&image)?;
        let target_metadata = std::fs::symlink_metadata(&target).ok();
        if target_metadata.is_some() {
            let digest = digest_file(&target, 128 * 1024 * 1024)?;
            let expected: Digest = tool::WINDOWS_X86_64_EXECUTABLE_SHA256
                .parse::<Digest>()
                .map_err(|error| error.to_string())?;
            if digest == expected {
                return status(&app, &collection);
            }
            if !confirmed_replacement {
                return Err("A different executable already exists. Confirm its recoverable replacement first.".into());
            }
        }

        let cache = app
            .path()
            .app_cache_dir()
            .map_err(|error| error.to_string())?
            .join("khmelonmix")
            .join(tool::VERSION);
        let archive = pinned_download::load(
            &pinned_download::Spec {
                url: tool::WINDOWS_X86_64_DOWNLOAD,
                size: tool::WINDOWS_X86_64_ARCHIVE_SIZE,
                sha256: tool::WINDOWS_X86_64_ARCHIVE_SHA256,
                cache_name: "windows-x86_64.zip",
                label: "KHMelonMix",
            },
            &cache,
            &mut |completed, total| job.report("downloading", completed, total),
        )?;
        if !job.report("validating", 0, archive.len() as u64) {
            return Err("KHMelonMix installation cancelled".into());
        }
        let payload = tool::decode_windows_x86_64(&archive).map_err(|error| error.to_string())?;
        let staging = tempfile::TempDir::new_in(&cache).map_err(|error| error.to_string())?;
        let staged_path = staging.path().join(tool::EXECUTABLE_NAME);
        let mut staged = File::create(&staged_path).map_err(|error| error.to_string())?;
        staged
            .write_all(payload.executable())
            .map_err(|error| error.to_string())?;
        staged.sync_all().map_err(|error| error.to_string())?;
        drop(staged);

        profile_install::require_stopped_clients()?;
        if moogle_store_steam::ensure_installation_idle(&collection)? != steam {
            return Err("Steam changed the installation metadata; no files were changed".into());
        }
        let expected: Digest = tool::WINDOWS_X86_64_EXECUTABLE_SHA256
            .parse::<Digest>()
            .map_err(|error| error.to_string())?;
        let original = target_metadata
            .as_ref()
            .map(|_| digest_file(&target, 128 * 1024 * 1024))
            .transpose()?;
        install_staged_executable(
            &image,
            staging.path(),
            original,
            expected,
            tool::WINDOWS_X86_64_EXECUTABLE_SIZE as u64,
            &job,
        )?;
        status(&app, &collection)
    })
    .await
    .map_err(|error| error.to_string())?
}

fn install_staged_executable(
    image: &Path,
    staging: &Path,
    original_digest: Option<Digest>,
    expected_digest: Digest,
    maximum_bytes: u64,
    job: &Job,
) -> Result<TransactionId> {
    let mut installer =
        match FileInstaller::open_existing(image).map_err(|error| error.to_string())? {
            Some(installer) => installer,
            None => FileInstaller::open(image, InstallationId::new())
                .map_err(|error| error.to_string())?,
        };
    if installer
        .transactions()
        .map_err(|error| error.to_string())?
        .iter()
        .any(|transaction| transaction.state() != TransactionState::RolledBack)
    {
        return Err("A KHMelonMix installation is already managed for this collection".into());
    }
    let plan = PatchPlan::new(installer.installation_id(), Vec::new())
        .map_err(|error| error.to_string())?;
    let build = StagedBuild {
        plan_id: plan.id(),
        staging_root: staging.to_path_buf(),
        changes: vec![StagedChange {
            destination: InstallPath::new(TARGET).map_err(|error| error.to_string())?,
            staged_path: InstallPath::new(tool::EXECUTABLE_NAME)
                .map_err(|error| error.to_string())?,
            new_digest: expected_digest,
            original_digest,
        }],
    };
    installer
        .install(
            &plan,
            &build,
            |snapshot| {
                let candidate = snapshot
                    .staging_root
                    .join(snapshot.changes[0].staged_path.as_path());
                let digest = digest_file(&candidate, maximum_bytes).map_err(|_| {
                    moogle_transaction::InstallError::Invalid("invalid KHMelonMix snapshot")
                })?;
                if digest != expected_digest {
                    return Err(moogle_transaction::InstallError::Invalid(
                        "KHMelonMix snapshot digest differs",
                    ));
                }
                Ok(())
            },
            &mut |event| job.event(event),
        )
        .map_err(|error| error.to_string())
}

fn recover_incomplete(image: &Path, job: &Job) -> Result<()> {
    let Some(mut installer) =
        FileInstaller::open_existing(image).map_err(|error| error.to_string())?
    else {
        return Ok(());
    };
    installer
        .recover(&mut |event| job.event(event))
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn remove_khmelonmix(
    app: tauri::AppHandle,
    root: String,
    operation_id: String,
) -> Result<Status> {
    let job = start_job(&app, operation_id, "checking")?;
    let running = Running(app.clone());
    tauri::async_runtime::spawn_blocking(move || {
        let _running = running;
        let collection = collection_root(Path::new(&root))?;
        profile_install::require_stopped_clients()?;
        let image = image_root(&collection)?;
        let Some(mut installer) =
            FileInstaller::open_existing(&image).map_err(|error| error.to_string())?
        else {
            return status(&app, &collection);
        };
        installer
            .recover(&mut |event| job.event(event))
            .map_err(|error| error.to_string())?;
        let transactions = installer
            .transactions()
            .map_err(|error| error.to_string())?;
        for transaction in transactions.into_iter().rev() {
            if transaction.state() == TransactionState::Committed
                && transaction
                    .entries
                    .iter()
                    .any(|entry| entry.destination.as_path() == Path::new(TARGET))
            {
                installer
                    .rollback(transaction.id, &mut |event| job.event(event))
                    .map_err(|error| error.to_string())?;
            }
        }
        drop(installer);
        status(&app, &collection)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn launch_khmelonmix(app: tauri::AppHandle, root: String, game: String) -> Result<()> {
    if app.state::<Jobs>().busy() || app.state::<profile_install::Jobs>().busy() {
        return Err("Wait for the active installation to finish".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let collection = collection_root(Path::new(&root))?;
        let current = status(&app, &collection)?;
        if !current.installed {
            return Err("Install KHMelonMix before launching a Nintendo DS game".into());
        }
        let config = load_config(&app)?;
        let directory = config
            .rom_directories
            .get(&display_path(&collection))
            .ok_or("Select a Nintendo DS ROM directory first")?;
        let roms =
            tool::inspect_rom_directory(Path::new(directory)).map_err(|error| error.to_string())?;
        let rom = match game.as_str() {
            "days" => roms.days,
            "recoded" => roms.recoded,
            _ => return Err("Unknown Nintendo DS game".into()),
        }
        .ok_or("The selected ROM is not available")?;
        let image = image_root(&collection)?;
        let executable = tool_executable(&image)?;
        let working_directory = executable
            .parent()
            .ok_or("Invalid KHMelonMix executable path")?;
        std::process::Command::new(&executable)
            .current_dir(working_directory)
            .arg("-f")
            .arg(rom.path)
            .spawn()
            .map_err(|error| error.to_string())?;
        Ok(())
    })
    .await
    .map_err(|error| error.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    fn job(cancelled: bool) -> Job {
        Job {
            cancel: AtomicBool::new(cancelled),
            progress: Mutex::new(Progress {
                operation_id: TransactionId::new().to_string(),
                phase: "checking".into(),
                completed: 0,
                total: 0,
                cancellable: true,
            }),
        }
    }

    fn digest(bytes: &[u8]) -> Digest {
        Digest::new(Sha256::digest(bytes).into())
    }

    #[test]
    fn tool_payload_replaces_and_rolls_back_an_existing_file() {
        let image = tempfile::tempdir().unwrap();
        let staging = tempfile::tempdir().unwrap();
        let target = image.path().join(TARGET);
        std::fs::create_dir_all(target.parent().unwrap()).unwrap();
        std::fs::write(&target, b"original").unwrap();
        std::fs::write(staging.path().join(tool::EXECUTABLE_NAME), b"replacement").unwrap();

        let transaction = install_staged_executable(
            image.path(),
            staging.path(),
            Some(digest(b"original")),
            digest(b"replacement"),
            64,
            &job(false),
        )
        .unwrap();
        assert_eq!(std::fs::read(&target).unwrap(), b"replacement");

        let mut installer = FileInstaller::open_existing(image.path()).unwrap().unwrap();
        installer
            .rollback(transaction, &mut |_| InstallControl::Continue)
            .unwrap();
        assert_eq!(std::fs::read(target).unwrap(), b"original");
    }

    #[test]
    fn cancelled_tool_install_leaves_no_destination() {
        let image = tempfile::tempdir().unwrap();
        let staging = tempfile::tempdir().unwrap();
        std::fs::write(staging.path().join(tool::EXECUTABLE_NAME), b"replacement").unwrap();
        let result = install_staged_executable(
            image.path(),
            staging.path(),
            None,
            digest(b"replacement"),
            64,
            &job(true),
        );
        assert!(result.is_err());
        assert!(!image.path().join(TARGET).exists());
    }
}
