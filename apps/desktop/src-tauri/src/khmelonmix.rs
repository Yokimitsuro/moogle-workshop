//! Optional KHMelonMix integration with pinned downloads and durable rollback.
use super::{display_path, pinned_download, profile_install};
use moogle_domain::{Digest, InstallPath, InstallationId, PatchPlan, TransactionId};
use moogle_external_tools::khmelonmix as tool;
use moogle_installation_pc::validate_product_root;
use moogle_transaction::{
    FileInstaller, InstallControl, InstallEvent, InstallerScope, StagedBuild, StagedChange,
    TransactionJournal, TransactionState,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};
use std::{
    collections::BTreeMap,
    fs::File,
    io::{Read, Write},
    path::{Component, Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, SystemTime},
};
use tauri::Manager;
use tauri_plugin_opener::OpenerExt;

type Result<T> = std::result::Result<T, String>;
const PRODUCT: &str = "kh-1.5-2.5";
const LEGACY_TARGET: &str = "melon/MelonMix.exe";
const COLLECTION_EXECUTABLE: &str = "Image/melon/MelonMix.exe";
const COLLECTION_ROMS_MARKER: &str = "Image/melon/roms/DELETE_ME";
const COLLECTION_LAUNCHER_BACKUP: &str = "KINGDOM HEARTS HD 1.5+2.5 Launcher backup.exe";
const ASSETS_DIRECTORY: &str = "assets";
const MAX_ASSET_FILES: usize = 4_000;
const MAX_ASSET_BYTES: u64 = 32 * 1024 * 1024 * 1024;
const MAX_DOWNLOAD_ENTRIES: usize = 4_096;
const MAX_CONFIG_BYTES: u64 = 128 * 1024;
const MAX_RELEASE_METADATA_BYTES: u64 = 256 * 1024;
const MAX_RELEASE_ARCHIVE_BYTES: usize = 512 * 1024 * 1024;
const RELEASE_API: &str = "https://api.github.com/repos/vitor251093/KHMelonMix/releases/latest";
const RELEASE_ASSET_NAME: &str = "MelonMix-windows-x86_64.zip";
const ASSETS_DOWNLOAD_URL: &str =
    "https://drive.google.com/drive/folders/1vQL7QZ0cQhjJ2TRFt_7u76yG9MGj6bkr?usp=sharing";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InstallMode {
    Standalone,
    Collection,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    supported: bool,
    configured: bool,
    installation_mode: Option<InstallMode>,
    version: String,
    installation_root: String,
    executable_path: String,
    installed: bool,
    managed: bool,
    needs_replacement_confirmation: bool,
    rom_directory: Option<String>,
    days_available: bool,
    recoded_available: bool,
    assets_installed: bool,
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

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateStatus {
    current_version: String,
    latest_version: String,
    available: bool,
    release_url: String,
    assets_url: &'static str,
}

struct Job {
    cancel: AtomicBool,
    must_finish: AtomicBool,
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
    /// Starts taking out the previous files. Stopping after this point would
    /// leave the player without a program that was working, so cancelling ends.
    fn begin_replacing(&self) -> Result<()> {
        if !self.report("restoring", 0, 0) {
            return Err("KHMelonMix installation cancelled".into());
        }
        self.must_finish.store(true, Ordering::Release);
        Ok(())
    }

    fn report(&self, phase: &str, completed: u64, total: u64) -> bool {
        let must_finish = self.must_finish.load(Ordering::Acquire);
        if let Ok(mut progress) = self.progress.lock() {
            progress.phase = phase.into();
            progress.completed = completed;
            progress.total = total;
            progress.cancellable = phase != "restoring" && !must_finish;
        }
        must_finish || !self.cancel.load(Ordering::Acquire)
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
    #[serde(default)]
    active_installation: Option<InstallationConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct InstallationConfig {
    mode: InstallMode,
    root: String,
    #[serde(default = "tool_version")]
    version: String,
    #[serde(default = "pinned_executable_size")]
    executable_size: u64,
    #[serde(default = "pinned_executable_sha256")]
    executable_sha256: String,
    #[serde(default)]
    rom_directory: Option<String>,
}

fn tool_version() -> String {
    tool::VERSION.into()
}

const fn pinned_executable_size() -> u64 {
    tool::WINDOWS_X86_64_EXECUTABLE_SIZE as u64
}

fn pinned_executable_sha256() -> String {
    tool::WINDOWS_X86_64_EXECUTABLE_SHA256.into()
}

#[derive(Debug, Clone)]
struct ReleaseArtifact {
    version: String,
    url: String,
    size: usize,
    sha256: String,
    release_url: String,
}

#[derive(Deserialize)]
struct GithubRelease {
    tag_name: String,
    html_url: String,
    assets: Vec<GithubAsset>,
}

#[derive(Deserialize)]
struct GithubAsset {
    name: String,
    size: usize,
    digest: Option<String>,
    browser_download_url: String,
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

fn pinned_release() -> ReleaseArtifact {
    ReleaseArtifact {
        version: tool::VERSION.into(),
        url: tool::WINDOWS_X86_64_DOWNLOAD.into(),
        size: tool::WINDOWS_X86_64_ARCHIVE_SIZE,
        sha256: tool::WINDOWS_X86_64_ARCHIVE_SHA256.into(),
        release_url: tool::DESCRIPTOR.releases_url.into(),
    }
}

fn latest_release() -> Result<ReleaseArtifact> {
    let client = reqwest::blocking::Client::builder()
        .user_agent("MoogleWorkshop/0.1")
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(20))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|error| error.to_string())?;
    let response = client
        .get(RELEASE_API)
        .header("Accept", "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2022-11-28")
        .send()
        .and_then(|response| response.error_for_status())
        .map_err(|error| format!("Could not check the latest KHMelonMix release: {error}"))?;
    if response
        .content_length()
        .is_some_and(|size| size > MAX_RELEASE_METADATA_BYTES)
    {
        return Err("KHMelonMix release metadata is too large".into());
    }
    let mut bytes = Vec::new();
    response
        .take(MAX_RELEASE_METADATA_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;
    if bytes.len() as u64 > MAX_RELEASE_METADATA_BYTES {
        return Err("KHMelonMix release metadata is too large".into());
    }
    let release: GithubRelease = serde_json::from_slice(&bytes)
        .map_err(|error| format!("Invalid KHMelonMix release metadata: {error}"))?;
    validate_release_metadata(release)
}

fn validate_release_metadata(release: GithubRelease) -> Result<ReleaseArtifact> {
    let version_text = release
        .tag_name
        .strip_prefix('v')
        .unwrap_or(&release.tag_name);
    let version = semver::Version::parse(version_text)
        .map_err(|_| "The latest KHMelonMix release does not use semantic versioning")?;
    let asset = release
        .assets
        .into_iter()
        .find(|asset| asset.name == RELEASE_ASSET_NAME)
        .ok_or("The latest KHMelonMix release has no Windows x86-64 archive")?;
    if asset.size == 0 || asset.size > MAX_RELEASE_ARCHIVE_BYTES {
        return Err("The latest KHMelonMix archive has an unsafe size".into());
    }
    let digest = asset
        .digest
        .ok_or("The latest KHMelonMix archive has no published SHA-256 digest")?;
    let sha256 = digest
        .strip_prefix("sha256:")
        .filter(|value| value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .ok_or("The latest KHMelonMix archive has an invalid SHA-256 digest")?
        .to_ascii_lowercase();
    let expected_url = format!(
        "https://github.com/vitor251093/KHMelonMix/releases/download/v{version}/{RELEASE_ASSET_NAME}"
    );
    if asset.browser_download_url != expected_url {
        return Err("The latest KHMelonMix archive URL is not approved".into());
    }
    let expected_page =
        format!("https://github.com/vitor251093/KHMelonMix/releases/tag/v{version}");
    if release.html_url != expected_page {
        return Err("The latest KHMelonMix release page is not approved".into());
    }
    Ok(ReleaseArtifact {
        version: version.to_string(),
        url: asset.browser_download_url,
        size: asset.size,
        sha256,
        release_url: tool::DESCRIPTOR.releases_url.into(),
    })
}

#[tauri::command]
pub async fn khmelonmix_update_status(app: tauri::AppHandle) -> Result<UpdateStatus> {
    tauri::async_runtime::spawn_blocking(move || {
        let current = load_config(&app)?
            .active_installation
            .map_or_else(|| tool::VERSION.into(), |installation| installation.version);
        let latest = latest_release()?;
        let current_version =
            semver::Version::parse(&current).unwrap_or_else(|_| semver::Version::new(0, 0, 0));
        let latest_version =
            semver::Version::parse(&latest.version).map_err(|error| error.to_string())?;
        Ok(UpdateStatus {
            current_version: current,
            latest_version: latest.version,
            available: latest_version > current_version,
            release_url: latest.release_url,
            assets_url: ASSETS_DOWNLOAD_URL,
        })
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub fn open_khmelonmix_assets_download(app: tauri::AppHandle) -> Result<()> {
    app.opener()
        .open_url(ASSETS_DOWNLOAD_URL, None::<String>)
        .map_err(|error| error.to_string())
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

fn regular_directory(root: &Path) -> Result<PathBuf> {
    let metadata = std::fs::symlink_metadata(root).map_err(|error| error.to_string())?;
    if !metadata.is_dir() || metadata.file_type().is_symlink() {
        return Err("The selected installation folder must be a regular directory".into());
    }
    root.canonicalize().map_err(|error| error.to_string())
}

fn installation_root(mode: InstallMode, root: &Path) -> Result<PathBuf> {
    match mode {
        InstallMode::Collection => collection_root(root),
        InstallMode::Standalone => regular_directory(root),
    }
}

fn executable_relative(mode: InstallMode) -> &'static str {
    match mode {
        InstallMode::Collection => COLLECTION_EXECUTABLE,
        InstallMode::Standalone => tool::EXECUTABLE_NAME,
    }
}

fn assets_relative(mode: InstallMode) -> &'static str {
    match mode {
        InstallMode::Collection => "Image/melon/assets",
        InstallMode::Standalone => ASSETS_DIRECTORY,
    }
}

fn tool_executable(mode: InstallMode, root: &Path) -> Result<PathBuf> {
    let relative = executable_relative(mode);
    let directory = root.join(Path::new(relative).parent().unwrap_or(Path::new("")));
    match std::fs::symlink_metadata(&directory) {
        Ok(metadata) if !metadata.is_dir() || metadata.file_type().is_symlink() => {
            return Err("The KHMelonMix directory is not a regular directory".into());
        }
        Ok(_) => (),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => (),
        Err(error) => return Err(error.to_string()),
    }
    let executable = root.join(relative);
    if executable.try_exists().map_err(|error| error.to_string())? {
        let canonical = executable
            .canonicalize()
            .map_err(|error| error.to_string())?;
        if !canonical.starts_with(root) {
            return Err("The KHMelonMix executable resolves outside its installation".into());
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

fn inspect_managed(
    root: &Path,
    executable: &str,
    assets: &str,
) -> Result<(bool, bool, Option<String>)> {
    let mut managed = false;
    let mut assets_installed = false;
    let mut issue = None;
    for scope in [
        InstallerScope::ExternalTools,
        InstallerScope::ExternalAssets,
        InstallerScope::Profiles,
    ] {
        if let Some(installer) =
            FileInstaller::open_existing_scoped(root, scope).map_err(|error| error.to_string())?
        {
            for transaction in installer
                .transactions()
                .map_err(|error| error.to_string())?
            {
                let targets_tool = transaction
                    .entries
                    .iter()
                    .any(|entry| entry.destination.as_path() == Path::new(executable));
                let targets_assets = transaction
                    .entries
                    .iter()
                    .any(|entry| entry.destination.as_path().starts_with(Path::new(assets)));
                if transaction.state() == TransactionState::Committed {
                    managed |= targets_tool;
                    assets_installed |= targets_assets;
                } else if transaction.state() != TransactionState::RolledBack
                    && (targets_tool || targets_assets)
                {
                    issue = Some("An interrupted KHMelonMix operation must be recovered".into());
                }
            }
        }
    }
    Ok((managed, assets_installed, issue))
}

fn standalone_tool_path(path: &Path) -> bool {
    [
        tool::EXECUTABLE_NAME,
        tool::COLLECTION_LAUNCHER_NAME,
        "MelonMix_GameSelector.bat",
        "MelonMix_KHDays.bat",
        "MelonMix_KHDays.ico",
        "MelonMix_KHReCoded.bat",
        "MelonMix_KHReCoded.ico",
        "roms/DELETE_ME",
    ]
    .iter()
    .any(|candidate| path == Path::new(candidate))
}

fn legacy_transaction_scope(
    mode: InstallMode,
    transaction: &TransactionJournal,
) -> Option<InstallerScope> {
    if transaction.entries.is_empty() || transaction.state() == TransactionState::RolledBack {
        return None;
    }
    let assets = Path::new(assets_relative(mode));
    let mut targets_tool = false;
    let mut targets_assets = false;
    for entry in &transaction.entries {
        let path = entry.destination.as_path();
        if path.starts_with(assets) {
            targets_assets = true;
            continue;
        }
        let owned = match mode {
            InstallMode::Standalone => standalone_tool_path(path),
            InstallMode::Collection => {
                path == Path::new(COLLECTION_EXECUTABLE)
                    || path == Path::new(COLLECTION_ROMS_MARKER)
                    || path == Path::new(COLLECTION_LAUNCHER_BACKUP)
                    || path == Path::new(tool::COLLECTION_LAUNCHER_NAME)
            }
        };
        if !owned {
            return None;
        }
        targets_tool = true;
    }
    if targets_tool {
        Some(InstallerScope::ExternalTools)
    } else if targets_assets {
        Some(InstallerScope::ExternalAssets)
    } else {
        None
    }
}

fn installer_identity(root: &Path) -> Result<InstallationId> {
    for scope in [
        InstallerScope::Profiles,
        InstallerScope::ExternalTools,
        InstallerScope::ExternalAssets,
    ] {
        if let Some(installer) =
            FileInstaller::open_existing_scoped(root, scope).map_err(|error| error.to_string())?
        {
            return Ok(installer.installation_id());
        }
    }
    Ok(InstallationId::new())
}

fn migrate_legacy_transactions(root: &Path, mode: InstallMode) -> Result<()> {
    let Some(mut profiles) = FileInstaller::open_existing_scoped(root, InstallerScope::Profiles)
        .map_err(|error| error.to_string())?
    else {
        return Ok(());
    };
    let migrations = profiles
        .transactions()
        .map_err(|error| error.to_string())?
        .into_iter()
        .filter_map(|transaction| {
            legacy_transaction_scope(mode, &transaction)
                .map(|scope| (transaction.id, transaction.state(), scope))
        })
        .collect::<Vec<_>>();
    for (_, state, _) in &migrations {
        if *state != TransactionState::Committed {
            return Err(
                "An interrupted external tool operation must be recovered in Settings before playing"
                    .into(),
            );
        }
    }
    for (transaction, _, scope) in migrations {
        let mut destination = match FileInstaller::open_existing_scoped(root, scope)
            .map_err(|error| error.to_string())?
        {
            Some(installer) => installer,
            None => FileInstaller::open_scoped(root, profiles.installation_id(), scope)
                .map_err(|error| error.to_string())?,
        };
        profiles
            .transfer_transaction_to(transaction, &mut destination)
            .map_err(|error| error.to_string())?;
    }
    Ok(())
}

pub(crate) fn migrate_legacy_collection_transactions(root: &Path) -> Result<()> {
    migrate_legacy_transactions(root, InstallMode::Collection)
}

fn empty_status() -> Status {
    Status {
        supported: cfg!(all(target_os = "windows", target_arch = "x86_64")),
        configured: false,
        installation_mode: None,
        version: tool::VERSION.into(),
        installation_root: String::new(),
        executable_path: String::new(),
        installed: false,
        managed: false,
        needs_replacement_confirmation: false,
        rom_directory: None,
        days_available: false,
        recoded_available: false,
        assets_installed: false,
        issue: None,
    }
}

/// Explains why a configured program cannot be used, before any ROM problem:
/// without the program, a missing ROM folder is usually only a consequence.
fn executable_issue(
    configured: bool,
    present: bool,
    valid: bool,
    executable: &Path,
) -> Option<String> {
    if present && !valid {
        return Some(if configured {
            "A different file already exists at the KHMelonMix destination".into()
        } else {
            "Another MelonMix.exe was already in the game".into()
        });
    }
    if configured && !present {
        let folder = executable.parent().unwrap_or(executable);
        return Some(format!(
            "KHMelonMix is missing from '{}'",
            display_path(folder)
        ));
    }
    None
}

fn status_for(
    app: &tauri::AppHandle,
    installation: InstallationConfig,
    configured: bool,
) -> Result<Status> {
    let root = match installation_root(installation.mode, Path::new(&installation.root)) {
        Ok(root) => root,
        // The whole folder is gone. Report it as a new installation, so the
        // player can put it back or install the program somewhere else.
        Err(_) if configured => {
            let executable =
                Path::new(&installation.root).join(executable_relative(installation.mode));
            return Ok(Status {
                version: installation.version,
                issue: executable_issue(true, false, false, &executable),
                ..empty_status()
            });
        }
        Err(error) => return Err(error),
    };
    if installation.mode == InstallMode::Collection {
        let _ = image_root(&root)?;
    }
    let executable = tool_executable(installation.mode, &root)?;
    let executable_metadata = std::fs::symlink_metadata(&executable).ok();
    let executable_digest = executable_metadata
        .as_ref()
        .filter(|metadata| {
            metadata.is_file()
                && !metadata.file_type().is_symlink()
                && metadata.len() == installation.executable_size
        })
        .map(|_| digest_file(&executable, installation.executable_size))
        .transpose()?;
    let expected: Digest = installation
        .executable_sha256
        .parse()
        .map_err(|error| format!("Invalid stored release digest: {error}"))?;
    let executable_valid = executable_digest == Some(expected);

    let (mut managed, assets_installed, mut issue) = inspect_managed(
        &root,
        executable_relative(installation.mode),
        assets_relative(installation.mode),
    )?;
    if installation.mode == InstallMode::Collection {
        let image = image_root(&root)?;
        let (legacy_managed, _, legacy_issue) =
            inspect_managed(&image, LEGACY_TARGET, "melon/assets")?;
        managed |= legacy_managed;
        issue = issue.or(legacy_issue);
    }
    // A legacy executable without an active installation record is not enough to
    // claim that the complete upstream layout was installed. This deliberately
    // sends older partial integrations through the new, recoverable setup flow.
    let installed = configured && executable_valid && managed;
    issue = issue.or_else(|| {
        executable_issue(
            configured,
            executable_metadata.is_some(),
            executable_valid,
            &executable,
        )
    });

    let legacy_rom = load_config(app)?
        .rom_directories
        .get(&display_path(&root))
        .cloned();
    let selected_roms = installation.rom_directory.or(legacy_rom).map(PathBuf::from);
    let inspected = selected_roms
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
            // The ROM folder can only be chosen once the program is installed.
            if installed {
                issue.get_or_insert_with(|| error.to_string());
            }
            (selected_roms.as_deref().map(display_path), false, false)
        }
    };

    let replacement_target = match installation.mode {
        InstallMode::Collection => root.join(tool::COLLECTION_LAUNCHER_NAME),
        InstallMode::Standalone => executable.clone(),
    };
    Ok(Status {
        supported: cfg!(all(target_os = "windows", target_arch = "x86_64")),
        configured,
        installation_mode: Some(installation.mode),
        version: installation.version,
        installation_root: display_path(&root),
        executable_path: display_path(&executable),
        installed,
        managed,
        needs_replacement_confirmation: !configured
            && replacement_target
                .try_exists()
                .map_err(|error| error.to_string())?,
        rom_directory,
        days_available,
        recoded_available,
        assets_installed,
        issue,
    })
}

#[tauri::command]
pub async fn khmelonmix_status(app: tauri::AppHandle, root: Option<String>) -> Result<Status> {
    tauri::async_runtime::spawn_blocking(move || {
        let config = load_config(&app)?;
        if let Some(installation) = config.active_installation {
            return status_for(&app, installation, true);
        }
        let Some(root) = root else {
            return Ok(empty_status());
        };
        status_for(
            &app,
            InstallationConfig {
                mode: InstallMode::Collection,
                root,
                version: tool::VERSION.into(),
                executable_size: pinned_executable_size(),
                executable_sha256: pinned_executable_sha256(),
                rom_directory: None,
            },
            false,
        )
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn set_khmelonmix_rom_directory(
    app: tauri::AppHandle,
    directory: String,
) -> Result<Status> {
    tauri::async_runtime::spawn_blocking(move || {
        let roms = tool::inspect_rom_directory(Path::new(&directory))
            .map_err(|error| error.to_string())?;
        if roms.days.is_none() && roms.recoded.is_none() {
            return Err("The selected directory contains neither days.nds nor recoded.nds".into());
        }
        let mut config = load_config(&app)?;
        let installation = config
            .active_installation
            .as_mut()
            .ok_or("Install KHMelonMix before selecting Nintendo DS ROMs")?;
        installation.rom_directory = Some(display_path(&roms.path));
        save_config(&app, &config)?;
        status_for(
            &app,
            config
                .active_installation
                .ok_or("Missing KHMelonMix installation")?,
            true,
        )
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
        must_finish: AtomicBool::new(false),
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
    mode: InstallMode,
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
        let root = installation_root(mode, Path::new(&root))?;
        let existing_config = load_config(&app)?.active_installation;
        let updating_same_installation = existing_config.as_ref().is_some_and(|installation| {
            installation.mode == mode && installation.root == display_path(&root)
        });
        if mode == InstallMode::Standalone {
            if !updating_same_installation {
                let entries = std::fs::read_dir(&root)
                    .map_err(|error| error.to_string())?
                    .collect::<std::result::Result<Vec<_>, _>>()
                    .map_err(|error| error.to_string())?;
                if !entries.is_empty() {
                    return Err("Choose an empty folder for the standalone installation".into());
                }
            }
        } else {
            let _ = image_root(&root)?;
            profile_install::require_stopped_clients(&root)?;
        }
        recover_incomplete(&root, &job)?;
        migrate_legacy_transactions(&root, mode)?;
        let steam = if mode == InstallMode::Collection {
            Some(moogle_store_steam::ensure_installation_idle(&root)?)
        } else {
            None
        };
        let (managed, _, _) =
            inspect_managed(&root, executable_relative(mode), assets_relative(mode))?;
        let replacement = match mode {
            InstallMode::Collection => root.join(tool::COLLECTION_LAUNCHER_NAME),
            InstallMode::Standalone => root.join(tool::EXECUTABLE_NAME),
        };
        if replacement
            .try_exists()
            .map_err(|error| error.to_string())?
            && !managed
            && !updating_same_installation
            && !confirmed_replacement
        {
            return Err("Confirm the recoverable replacement before installing KHMelonMix".into());
        }

        let release = latest_release().unwrap_or_else(|_| pinned_release());
        let cache = app
            .path()
            .app_cache_dir()
            .map_err(|error| error.to_string())?
            .join("khmelonmix")
            .join(&release.version);
        let archive = pinned_download::load(
            &pinned_download::Spec {
                url: &release.url,
                size: release.size,
                sha256: &release.sha256,
                cache_name: "windows-x86_64.zip",
                label: "KHMelonMix",
            },
            &cache,
            &mut |completed, total| job.report("downloading", completed, total),
        )?;
        if !job.report("validating", 0, archive.len() as u64) {
            return Err("KHMelonMix installation cancelled".into());
        }
        let payload = if release.version == tool::VERSION
            && release.size == tool::WINDOWS_X86_64_ARCHIVE_SIZE
            && release.sha256 == tool::WINDOWS_X86_64_ARCHIVE_SHA256
        {
            tool::decode_windows_x86_64(&archive)
        } else {
            tool::decode_verified_windows_release(&archive, release.size, &release.sha256)
        }
        .map_err(|error| error.to_string())?;
        let executable_size = payload.executable().len() as u64;
        let executable_sha256 = format!("{:x}", Sha256::digest(payload.executable()));
        let staging = tempfile::TempDir::new_in(&cache).map_err(|error| error.to_string())?;

        profile_install::require_stopped_clients(&root)?;
        if steam.is_some() && moogle_store_steam::ensure_installation_idle(&root).ok() != steam {
            return Err("Steam changed the installation metadata; no files were changed".into());
        }
        remove_previous(&root, InstallerScope::ExternalTools, mode, &job)?;
        let (managed, _, _) =
            inspect_managed(&root, executable_relative(mode), assets_relative(mode))?;
        let changes = stage_release(mode, &root, &payload, staging.path(), managed, &job)?;
        install_staged_files(
            &root,
            staging.path(),
            changes,
            InstallerScope::ExternalTools,
            &job,
        )?;
        let previous_roms = existing_config.and_then(|value| value.rom_directory);
        let installation = InstallationConfig {
            mode,
            root: display_path(&root),
            version: release.version,
            executable_size,
            executable_sha256,
            rom_directory: previous_roms,
        };
        let mut config = load_config(&app)?;
        config.active_installation = Some(installation.clone());
        save_config(&app, &config)?;
        status_for(&app, installation, true)
    })
    .await
    .map_err(|error| error.to_string())?
}

fn write_staged(staging: &Path, relative: &str, bytes: &[u8]) -> Result<Digest> {
    let destination = staging.join(relative);
    let parent = destination.parent().ok_or("Invalid staged path")?;
    std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    let mut file = File::create(&destination).map_err(|error| error.to_string())?;
    file.write_all(bytes).map_err(|error| error.to_string())?;
    file.sync_all().map_err(|error| error.to_string())?;
    Ok(Digest::new(Sha256::digest(bytes).into()))
}

fn add_staged_change(
    changes: &mut Vec<StagedChange>,
    root: &Path,
    staging: &Path,
    destination: &str,
    source: &str,
    bytes: &[u8],
) -> Result<()> {
    let new_digest = write_staged(staging, source, bytes)?;
    let destination = InstallPath::new(destination).map_err(|error| error.to_string())?;
    let original_digest = original_digest(root, &destination, 512 * 1024 * 1024)?;
    changes.push(StagedChange {
        destination,
        staged_path: InstallPath::new(source).map_err(|error| error.to_string())?,
        new_digest,
        original_digest,
    });
    Ok(())
}

fn stage_release(
    mode: InstallMode,
    root: &Path,
    payload: &tool::WindowsPayload,
    staging: &Path,
    managed: bool,
    job: &Job,
) -> Result<Vec<StagedChange>> {
    let mut changes = Vec::new();
    match mode {
        InstallMode::Standalone => {
            for (name, bytes) in payload.files() {
                add_staged_change(&mut changes, root, staging, name, name, bytes)?;
            }
        }
        InstallMode::Collection => {
            let launcher = payload
                .file(tool::COLLECTION_LAUNCHER_NAME)
                .ok_or("Verified archive is missing the collection launcher")?;
            if !managed {
                let original_path = root.join(tool::COLLECTION_LAUNCHER_NAME);
                let metadata = std::fs::symlink_metadata(&original_path)
                    .map_err(|_| "The original collection launcher was not found")?;
                if !metadata.is_file()
                    || metadata.file_type().is_symlink()
                    || metadata.len() > 128 * 1024 * 1024
                {
                    return Err(
                        "The original collection launcher is not a safe regular file".into(),
                    );
                }
                let mut original = Vec::with_capacity(metadata.len() as usize);
                File::open(&original_path)
                    .map_err(|error| error.to_string())?
                    .take(128 * 1024 * 1024 + 1)
                    .read_to_end(&mut original)
                    .map_err(|error| error.to_string())?;
                add_staged_change(
                    &mut changes,
                    root,
                    staging,
                    "KINGDOM HEARTS HD 1.5+2.5 Launcher backup.exe",
                    "original-launcher.exe",
                    &original,
                )?;
            }
            add_staged_change(
                &mut changes,
                root,
                staging,
                tool::COLLECTION_LAUNCHER_NAME,
                "collection-launcher.exe",
                launcher,
            )?;
            add_staged_change(
                &mut changes,
                root,
                staging,
                COLLECTION_EXECUTABLE,
                "Image/melon/MelonMix.exe",
                payload.executable(),
            )?;
            add_staged_change(
                &mut changes,
                root,
                staging,
                COLLECTION_ROMS_MARKER,
                "Image/melon/roms/DELETE_ME",
                payload
                    .file("roms/DELETE_ME")
                    .ok_or("Verified archive is missing the ROM folder marker")?,
            )?;
        }
    }
    if !job.report("staging", changes.len() as u64, changes.len() as u64) {
        return Err("KHMelonMix installation cancelled".into());
    }
    Ok(changes)
}

/// Puts back what earlier operations in this scope replaced, newest first.
/// Files that did not come from Moogle Workshop are never touched.
fn restore_scope(root: &Path, scope: InstallerScope, mode: InstallMode, job: &Job) -> Result<()> {
    let Some(mut installer) =
        FileInstaller::open_existing_scoped(root, scope).map_err(|error| error.to_string())?
    else {
        return Ok(());
    };
    for transaction in committed_tool_transactions(&installer, mode)?
        .into_iter()
        .rev()
    {
        installer
            .rollback(transaction, &mut |event| job.event(event))
            .map_err(|error| error.to_string())?;
    }
    Ok(())
}

fn committed_tool_transactions(
    installer: &FileInstaller,
    mode: InstallMode,
) -> Result<Vec<TransactionId>> {
    Ok(installer
        .transactions()
        .map_err(|error| error.to_string())?
        .into_iter()
        .filter(|transaction| {
            transaction.state() == TransactionState::Committed
                && legacy_transaction_scope(mode, transaction).is_some()
        })
        .map(|transaction| transaction.id)
        .collect())
}

/// The installer accepts one committed operation per scope, so an update or a
/// second installation first takes out the previous one.
fn remove_previous(
    root: &Path,
    scope: InstallerScope,
    mode: InstallMode,
    job: &Job,
) -> Result<bool> {
    let installed = match FileInstaller::open_existing_scoped(root, scope)
        .map_err(|error| error.to_string())?
    {
        Some(installer) => !committed_tool_transactions(&installer, mode)?.is_empty(),
        None => false,
    };
    if installed {
        job.begin_replacing()?;
        restore_scope(root, scope, mode, job)?;
    }
    Ok(installed)
}

/// Assets can take minutes to stage, so the previous ones stay in place until
/// the new ones are ready. Their originals are only known after that.
fn replace_assets(
    root: &Path,
    mode: InstallMode,
    staging: &Path,
    mut changes: Vec<StagedChange>,
    job: &Job,
) -> Result<TransactionId> {
    let scope = InstallerScope::ExternalAssets;
    if remove_previous(root, scope, mode, job)? {
        for change in &mut changes {
            change.original_digest = original_digest(root, &change.destination, MAX_ASSET_BYTES)?;
        }
    }
    install_staged_files(root, staging, changes, scope, job)
}

fn original_digest(root: &Path, destination: &InstallPath, limit: u64) -> Result<Option<Digest>> {
    let target = root.join(destination.as_path());
    if target.try_exists().map_err(|error| error.to_string())? {
        digest_file(&target, limit).map(Some)
    } else {
        Ok(None)
    }
}

fn install_staged_files(
    root: &Path,
    staging: &Path,
    changes: Vec<StagedChange>,
    scope: InstallerScope,
    job: &Job,
) -> Result<TransactionId> {
    let mut installer = match FileInstaller::open_existing_scoped(root, scope)
        .map_err(|error| error.to_string())?
    {
        Some(installer) => installer,
        None => FileInstaller::open_scoped(root, installer_identity(root)?, scope)
            .map_err(|error| error.to_string())?,
    };
    let plan = PatchPlan::new(installer.installation_id(), Vec::new())
        .map_err(|error| error.to_string())?;
    let build = StagedBuild {
        plan_id: plan.id(),
        staging_root: staging.to_path_buf(),
        changes,
    };
    installer
        .install(
            &plan,
            &build,
            |snapshot| {
                for change in &snapshot.changes {
                    let candidate = snapshot.staging_root.join(change.staged_path.as_path());
                    let digest = digest_file(&candidate, 512 * 1024 * 1024).map_err(|_| {
                        moogle_transaction::InstallError::Invalid("invalid KHMelonMix snapshot")
                    })?;
                    if digest != change.new_digest {
                        return Err(moogle_transaction::InstallError::Invalid(
                            "KHMelonMix snapshot digest differs",
                        ));
                    }
                }
                Ok(())
            },
            &mut |event| job.event(event),
        )
        .map_err(|error| error.to_string())
}

fn recover_incomplete(root: &Path, job: &Job) -> Result<()> {
    for scope in [
        InstallerScope::Profiles,
        InstallerScope::ExternalTools,
        InstallerScope::ExternalAssets,
    ] {
        if let Some(mut installer) =
            FileInstaller::open_existing_scoped(root, scope).map_err(|error| error.to_string())?
        {
            installer
                .recover(&mut |event| job.event(event))
                .map_err(|error| error.to_string())?;
        }
    }
    Ok(())
}

#[derive(Debug)]
struct AssetSource {
    path: PathBuf,
    relative: String,
    size: u64,
}

#[derive(Debug)]
struct ArchiveAssetSource {
    index: usize,
    relative: String,
    size: u64,
}

#[derive(Debug)]
enum DownloadedAssets {
    Directory(PathBuf),
    Archive(PathBuf),
}

fn asset_source_root(selected: &Path) -> Result<PathBuf> {
    let selected = regular_directory(selected)?;
    if selected
        .file_name()
        .is_some_and(|name| name.to_string_lossy().eq_ignore_ascii_case("assets"))
    {
        return Ok(selected);
    }
    let nested = selected.join(ASSETS_DIRECTORY);
    if nested.try_exists().map_err(|error| error.to_string())? {
        return regular_directory(&nested);
    }
    Err("Select the downloaded assets folder, or its parent folder".into())
}

fn collect_asset_sources(selected: &Path) -> Result<Vec<AssetSource>> {
    let root = asset_source_root(selected)?;
    let mut pending = vec![root.clone()];
    let mut files = Vec::new();
    let mut total = 0_u64;
    while let Some(directory) = pending.pop() {
        for entry in std::fs::read_dir(&directory).map_err(|error| error.to_string())? {
            let entry = entry.map_err(|error| error.to_string())?;
            let metadata = entry.metadata().map_err(|error| error.to_string())?;
            if entry
                .file_type()
                .map_err(|error| error.to_string())?
                .is_symlink()
            {
                return Err("The assets folder cannot contain symbolic links".into());
            }
            let path = entry.path();
            if metadata.is_dir() {
                pending.push(path);
                continue;
            }
            if !metadata.is_file() {
                return Err("The assets folder contains an unsupported filesystem entry".into());
            }
            let canonical = path.canonicalize().map_err(|error| error.to_string())?;
            if !canonical.starts_with(&root) {
                return Err("An asset resolves outside the selected folder".into());
            }
            let relative = canonical
                .strip_prefix(&root)
                .map_err(|error| error.to_string())?
                .to_string_lossy()
                .replace('\\', "/");
            if relative.is_empty() {
                return Err("Invalid empty asset path".into());
            }
            total = total
                .checked_add(metadata.len())
                .ok_or("Assets size overflow")?;
            if total > MAX_ASSET_BYTES {
                return Err("The assets folder exceeds the supported 32 GiB limit".into());
            }
            files.push(AssetSource {
                path: canonical,
                relative,
                size: metadata.len(),
            });
            if files.len() > MAX_ASSET_FILES {
                return Err("The assets folder contains more than 4,000 files and cannot be installed atomically".into());
            }
        }
    }
    if files.is_empty() {
        return Err("The selected assets folder is empty".into());
    }
    files.sort_by(|left, right| left.relative.cmp(&right.relative));
    Ok(files)
}

fn downloaded_assets(downloads: &Path) -> Result<DownloadedAssets> {
    let downloads = regular_directory(downloads)?;
    let mut candidates = Vec::new();
    let mut count = 0_usize;
    for entry in std::fs::read_dir(&downloads).map_err(|error| error.to_string())? {
        count += 1;
        if count > MAX_DOWNLOAD_ENTRIES {
            return Err("The Downloads folder contains too many entries to search safely".into());
        }
        let entry = entry.map_err(|error| error.to_string())?;
        let file_type = entry.file_type().map_err(|error| error.to_string())?;
        if file_type.is_symlink() {
            continue;
        }
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
        let candidate = if file_type.is_dir()
            && (name == ASSETS_DIRECTORY || name.contains("melonmix"))
            && asset_source_root(&path).is_ok()
        {
            Some(DownloadedAssets::Directory(path))
        } else if file_type.is_file()
            && path
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("zip"))
            && (name.contains("melonmix") || name.contains("assets"))
        {
            Some(DownloadedAssets::Archive(path))
        } else {
            None
        };
        if let Some(candidate) = candidate {
            let modified = entry
                .metadata()
                .and_then(|metadata| metadata.modified())
                .unwrap_or(SystemTime::UNIX_EPOCH);
            candidates.push((modified, candidate));
        }
    }
    candidates.sort_by_key(|candidate| candidate.0);
    candidates.pop().map(|(_, candidate)| candidate).ok_or_else(|| {
        "No downloaded KHMelonMix assets were found. Download the official folder, leave its ZIP or extracted assets folder in Downloads, and try again".into()
    })
}

fn archive_relative_asset(path: &Path) -> Option<String> {
    let components = path
        .components()
        .map(|component| match component {
            Component::Normal(value) => Some(value.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect::<Option<Vec<_>>>()?;
    let assets = components
        .iter()
        .position(|component| component.eq_ignore_ascii_case(ASSETS_DIRECTORY))?;
    if assets + 1 >= components.len() {
        return None;
    }
    Some(components[assets + 1..].join("/"))
}

fn collect_archive_asset_sources(archive_path: &Path) -> Result<Vec<ArchiveAssetSource>> {
    let file = File::open(archive_path).map_err(|error| error.to_string())?;
    let mut archive = zip::ZipArchive::new(file).map_err(|error| error.to_string())?;
    if archive.len() > MAX_DOWNLOAD_ENTRIES {
        return Err("The downloaded assets archive contains too many entries".into());
    }
    let mut sources = Vec::new();
    let mut paths = BTreeMap::<String, ()>::new();
    let mut total = 0_u64;
    for index in 0..archive.len() {
        let entry = archive.by_index(index).map_err(|error| error.to_string())?;
        if entry.is_dir() {
            continue;
        }
        if entry.unix_mode().is_some_and(|mode| {
            let kind = mode & 0o170000;
            kind != 0 && kind != 0o100000
        }) {
            return Err(
                "The downloaded assets archive contains a symbolic link or special file".into(),
            );
        }
        let enclosed = entry
            .enclosed_name()
            .ok_or("The downloaded assets archive contains an unsafe path")?;
        let Some(relative) = archive_relative_asset(&enclosed) else {
            continue;
        };
        let collision_key = relative.to_ascii_lowercase();
        if paths.insert(collision_key, ()).is_some() {
            return Err("The downloaded assets archive contains duplicate Windows paths".into());
        }
        total = total
            .checked_add(entry.size())
            .ok_or("Assets size overflow")?;
        if total > MAX_ASSET_BYTES {
            return Err("The downloaded assets archive exceeds the supported 32 GiB limit".into());
        }
        sources.push(ArchiveAssetSource {
            index,
            relative,
            size: entry.size(),
        });
        if sources.len() > MAX_ASSET_FILES {
            return Err("The downloaded assets archive contains more than 4,000 files".into());
        }
    }
    if sources.is_empty() {
        return Err("The downloaded ZIP does not contain an assets folder".into());
    }
    sources.sort_by(|left, right| left.relative.cmp(&right.relative));
    Ok(sources)
}

fn stage_archive_assets(
    mode: InstallMode,
    root: &Path,
    archive_path: &Path,
    staging: &Path,
    job: &Job,
) -> Result<Vec<StagedChange>> {
    let sources = collect_archive_asset_sources(archive_path)?;
    let total = sources
        .iter()
        .try_fold(0_u64, |sum, source| sum.checked_add(source.size))
        .ok_or("Assets size overflow")?;
    let file = File::open(archive_path).map_err(|error| error.to_string())?;
    let mut archive = zip::ZipArchive::new(file).map_err(|error| error.to_string())?;
    let mut completed = 0_u64;
    let mut changes = Vec::with_capacity(sources.len());
    for source in sources {
        let destination = format!("{}/{}", assets_relative(mode), source.relative);
        let staged_relative = format!("asset-staging/{}", source.relative);
        let staged_path = staging.join(&staged_relative);
        std::fs::create_dir_all(staged_path.parent().ok_or("Invalid asset path")?)
            .map_err(|error| error.to_string())?;
        let mut input = archive
            .by_index(source.index)
            .map_err(|error| error.to_string())?;
        let mut output = File::options()
            .write(true)
            .create_new(true)
            .open(&staged_path)
            .map_err(|error| error.to_string())?;
        let mut hasher = Sha256::new();
        let mut remaining = source.size;
        let mut buffer = [0_u8; 64 * 1024];
        while remaining > 0 {
            if !job.report("staging", completed, total) {
                return Err("KHMelonMix assets installation cancelled".into());
            }
            let limit = usize::try_from(remaining.min(buffer.len() as u64))
                .map_err(|_| "Assets size overflow")?;
            let count = input
                .read(&mut buffer[..limit])
                .map_err(|error| error.to_string())?;
            if count == 0 {
                return Err("The downloaded assets archive ended unexpectedly".into());
            }
            output
                .write_all(&buffer[..count])
                .map_err(|error| error.to_string())?;
            hasher.update(&buffer[..count]);
            remaining -= count as u64;
            completed = completed
                .checked_add(count as u64)
                .ok_or("Assets size overflow")?;
        }
        let mut extra = [0_u8; 1];
        if input.read(&mut extra).map_err(|error| error.to_string())? != 0 {
            return Err("The downloaded assets archive entry exceeds its declared size".into());
        }
        output.sync_all().map_err(|error| error.to_string())?;
        let destination = InstallPath::new(&destination).map_err(|error| error.to_string())?;
        let original_digest = original_digest(root, &destination, MAX_ASSET_BYTES)?;
        changes.push(StagedChange {
            destination,
            staged_path: InstallPath::new(&staged_relative).map_err(|error| error.to_string())?,
            new_digest: Digest::new(hasher.finalize().into()),
            original_digest,
        });
    }
    if !job.report("staging", total, total) {
        return Err("KHMelonMix assets installation cancelled".into());
    }
    Ok(changes)
}

fn stage_local_assets(
    mode: InstallMode,
    root: &Path,
    selected: &Path,
    staging: &Path,
    job: &Job,
) -> Result<Vec<StagedChange>> {
    let sources = collect_asset_sources(selected)?;
    let total = sources
        .iter()
        .try_fold(0_u64, |sum, source| sum.checked_add(source.size))
        .ok_or("Assets size overflow")?;
    let mut completed = 0_u64;
    let mut changes = Vec::with_capacity(sources.len());
    for source in sources {
        let destination = format!("{}/{}", assets_relative(mode), source.relative);
        let staged_relative = format!("asset-staging/{}", source.relative);
        let staged_path = staging.join(&staged_relative);
        std::fs::create_dir_all(staged_path.parent().ok_or("Invalid asset path")?)
            .map_err(|error| error.to_string())?;
        let mut input = File::open(&source.path).map_err(|error| error.to_string())?;
        let mut output = File::create(&staged_path).map_err(|error| error.to_string())?;
        let mut hasher = Sha256::new();
        let mut buffer = [0_u8; 64 * 1024];
        loop {
            if !job.report("staging", completed, total) {
                return Err("KHMelonMix assets installation cancelled".into());
            }
            let count = input.read(&mut buffer).map_err(|error| error.to_string())?;
            if count == 0 {
                break;
            }
            output
                .write_all(&buffer[..count])
                .map_err(|error| error.to_string())?;
            hasher.update(&buffer[..count]);
            completed = completed
                .checked_add(count as u64)
                .ok_or("Assets size overflow")?;
        }
        output.sync_all().map_err(|error| error.to_string())?;
        let destination = InstallPath::new(&destination).map_err(|error| error.to_string())?;
        let original_digest = original_digest(root, &destination, MAX_ASSET_BYTES)?;
        changes.push(StagedChange {
            destination,
            staged_path: InstallPath::new(&staged_relative).map_err(|error| error.to_string())?,
            new_digest: Digest::new(hasher.finalize().into()),
            original_digest,
        });
    }
    if !job.report("staging", total, total) {
        return Err("KHMelonMix assets installation cancelled".into());
    }
    Ok(changes)
}

#[tauri::command]
pub async fn install_khmelonmix_assets(
    app: tauri::AppHandle,
    operation_id: String,
) -> Result<Status> {
    let job = start_job(&app, operation_id, "checking")?;
    let running = Running(app.clone());
    tauri::async_runtime::spawn_blocking(move || {
        let _running = running;
        let config = load_config(&app)?;
        let installation = config
            .active_installation
            .ok_or("Install KHMelonMix before adding optional assets")?;
        let root = installation_root(installation.mode, Path::new(&installation.root))?;
        profile_install::require_stopped_clients(&root)?;
        recover_incomplete(&root, &job)?;
        migrate_legacy_transactions(&root, installation.mode)?;
        let staging = tempfile::TempDir::new_in(
            app.path()
                .app_cache_dir()
                .map_err(|error| error.to_string())?,
        )
        .map_err(|error| error.to_string())?;
        let downloads = app
            .path()
            .download_dir()
            .map_err(|error| error.to_string())?;
        let source = downloaded_assets(&downloads)?;
        let changes = match source {
            DownloadedAssets::Directory(directory) => {
                stage_local_assets(installation.mode, &root, &directory, staging.path(), &job)?
            }
            DownloadedAssets::Archive(archive) => {
                stage_archive_assets(installation.mode, &root, &archive, staging.path(), &job)?
            }
        };
        replace_assets(&root, installation.mode, staging.path(), changes, &job)?;
        status_for(&app, installation, true)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn remove_khmelonmix(app: tauri::AppHandle, operation_id: String) -> Result<Status> {
    let job = start_job(&app, operation_id, "checking")?;
    let running = Running(app.clone());
    tauri::async_runtime::spawn_blocking(move || {
        let _running = running;
        let mut config = load_config(&app)?;
        let installation = config
            .active_installation
            .clone()
            .ok_or("KHMelonMix is not configured")?;
        let root = installation_root(installation.mode, Path::new(&installation.root))?;
        profile_install::require_stopped_clients(&root)?;
        recover_incomplete(&root, &job)?;
        migrate_legacy_transactions(&root, installation.mode)?;
        for scope in [
            InstallerScope::ExternalAssets,
            InstallerScope::ExternalTools,
        ] {
            restore_scope(&root, scope, installation.mode, &job)?;
        }
        if installation.mode == InstallMode::Collection {
            let image = image_root(&root)?;
            if let Some(mut legacy) =
                FileInstaller::open_existing(&image).map_err(|error| error.to_string())?
            {
                legacy
                    .recover(&mut |event| job.event(event))
                    .map_err(|error| error.to_string())?;
                for transaction in legacy
                    .transactions()
                    .map_err(|error| error.to_string())?
                    .into_iter()
                    .rev()
                {
                    if transaction.state() == TransactionState::Committed
                        && transaction
                            .entries
                            .iter()
                            .any(|entry| entry.destination.as_path() == Path::new(LEGACY_TARGET))
                    {
                        legacy
                            .rollback(transaction.id, &mut |event| job.event(event))
                            .map_err(|error| error.to_string())?;
                    }
                }
            }
        }
        config.active_installation = None;
        save_config(&app, &config)?;
        Ok(empty_status())
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn launch_khmelonmix(app: tauri::AppHandle, game: String) -> Result<()> {
    if app.state::<Jobs>().busy() || app.state::<profile_install::Jobs>().busy() {
        return Err("Wait for the active installation to finish".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let config = load_config(&app)?;
        let installation = config
            .active_installation
            .ok_or("Install KHMelonMix before launching a Nintendo DS game")?;
        let current = status_for(&app, installation.clone(), true)?;
        if !current.installed {
            return Err("Install KHMelonMix before launching a Nintendo DS game".into());
        }
        // The status also covers a ROM folder saved by older versions.
        let directory = current
            .rom_directory
            .as_deref()
            .ok_or("Select a Nintendo DS ROM directory first")?;
        let roms =
            tool::inspect_rom_directory(Path::new(directory)).map_err(|error| error.to_string())?;
        let rom = match game.as_str() {
            "days" => roms.days,
            "recoded" => roms.recoded,
            _ => return Err("Unknown Nintendo DS game".into()),
        }
        .ok_or("The selected ROM is not available")?;
        let root = installation_root(installation.mode, Path::new(&installation.root))?;
        let executable = tool_executable(installation.mode, &root)?;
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
            must_finish: AtomicBool::new(false),
            progress: Mutex::new(Progress {
                operation_id: TransactionId::new().to_string(),
                phase: "checking".into(),
                completed: 0,
                total: 0,
                cancellable: true,
            }),
        }
    }

    #[test]
    fn tool_payload_replaces_and_rolls_back_an_existing_file() {
        let image = tempfile::tempdir().unwrap();
        let staging = tempfile::tempdir().unwrap();
        let target = image.path().join(LEGACY_TARGET);
        std::fs::create_dir_all(target.parent().unwrap()).unwrap();
        std::fs::write(&target, b"original").unwrap();
        let mut changes = Vec::new();
        add_staged_change(
            &mut changes,
            image.path(),
            staging.path(),
            LEGACY_TARGET,
            tool::EXECUTABLE_NAME,
            b"replacement",
        )
        .unwrap();

        let transaction = install_staged_files(
            image.path(),
            staging.path(),
            changes,
            InstallerScope::ExternalTools,
            &job(false),
        )
        .unwrap();
        assert_eq!(std::fs::read(&target).unwrap(), b"replacement");

        let mut installer =
            FileInstaller::open_existing_scoped(image.path(), InstallerScope::ExternalTools)
                .unwrap()
                .unwrap();
        installer
            .rollback(transaction, &mut |_| InstallControl::Continue)
            .unwrap();
        assert_eq!(std::fs::read(target).unwrap(), b"original");
    }

    #[test]
    fn a_missing_program_is_reported_with_the_folder_to_put_back() {
        let executable = Path::new("Image").join("melon").join("MelonMix.exe");
        let folder = Path::new("Image").join("melon");
        assert_eq!(
            executable_issue(true, false, false, &executable),
            Some(format!("KHMelonMix is missing from '{}'", folder.display()))
        );
        // Nothing is wrong before the first installation or once it is healthy.
        assert_eq!(executable_issue(false, false, false, &executable), None);
        assert_eq!(executable_issue(true, true, true, &executable), None);
        assert!(
            executable_issue(true, true, false, &executable)
                .is_some_and(|issue| issue.starts_with("A different file"))
        );
        // The player's own copy is not a fault before installing.
        assert!(
            executable_issue(false, true, false, &executable)
                .is_some_and(|issue| issue.starts_with("Another MelonMix.exe"))
        );
    }

    fn install_tool(root: &Path, bytes: &[u8], job: &Job) -> Result<bool> {
        let scope = InstallerScope::ExternalTools;
        let replaced = remove_previous(root, scope, InstallMode::Collection, job)?;
        let staging = tempfile::tempdir().unwrap();
        let mut changes = Vec::new();
        add_staged_change(
            &mut changes,
            root,
            staging.path(),
            COLLECTION_EXECUTABLE,
            tool::EXECUTABLE_NAME,
            bytes,
        )?;
        install_staged_files(root, staging.path(), changes, scope, job)?;
        Ok(replaced)
    }

    #[test]
    fn updating_and_reinstalling_keep_the_very_first_original() {
        for renamed in [false, true] {
            let root = tempfile::tempdir().unwrap();
            let folder = root.path().join("Image/melon");
            let target = root.path().join(COLLECTION_EXECUTABLE);
            std::fs::create_dir_all(&folder).unwrap();
            std::fs::write(&target, b"original").unwrap();
            assert!(!install_tool(root.path(), b"0.9.3", &job(false)).unwrap());
            std::fs::write(folder.join("days.sav"), b"save").unwrap();
            if renamed {
                std::fs::rename(&folder, root.path().join("Image/melon.backup")).unwrap();
            }

            assert!(install_tool(root.path(), b"0.9.4", &job(false)).unwrap());
            assert_eq!(std::fs::read(&target).unwrap(), b"0.9.4");

            restore_scope(
                root.path(),
                InstallerScope::ExternalTools,
                InstallMode::Collection,
                &job(false),
            )
            .unwrap();
            assert_eq!(std::fs::read(&target).unwrap(), b"original");
            let kept = if renamed {
                "Image/melon.backup"
            } else {
                "Image/melon"
            };
            assert_eq!(
                std::fs::read(root.path().join(kept).join("days.sav")).unwrap(),
                b"save"
            );
        }
    }

    #[test]
    fn assets_can_be_installed_again_and_return_to_the_originals() {
        let root = tempfile::tempdir().unwrap();
        let mode = InstallMode::Collection;
        let folder = root.path().join(assets_relative(mode));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("intro.ogg"), b"original").unwrap();
        for (intro, extra) in [("first", "old.ogg"), ("second", "new.ogg")] {
            let downloaded = tempfile::tempdir().unwrap();
            let source = downloaded.path().join(ASSETS_DIRECTORY);
            std::fs::create_dir(&source).unwrap();
            std::fs::write(source.join("intro.ogg"), intro).unwrap();
            std::fs::write(source.join(extra), extra).unwrap();
            let staging = tempfile::tempdir().unwrap();
            let changes =
                stage_local_assets(mode, root.path(), &source, staging.path(), &job(false))
                    .unwrap();
            replace_assets(root.path(), mode, staging.path(), changes, &job(false)).unwrap();
            assert_eq!(
                std::fs::read(folder.join("intro.ogg")).unwrap(),
                intro.as_bytes()
            );
        }
        // Files that only the first download had do not stay behind.
        assert!(!folder.join("old.ogg").exists());
        assert!(folder.join("new.ogg").exists());

        let scope = InstallerScope::ExternalAssets;
        restore_scope(root.path(), scope, mode, &job(false)).unwrap();
        assert_eq!(
            std::fs::read(folder.join("intro.ogg")).unwrap(),
            b"original"
        );
        assert!(!folder.join("new.ogg").exists());
    }

    #[test]
    fn cancelling_an_update_never_leaves_the_player_without_the_program() {
        let root = tempfile::tempdir().unwrap();
        let target = root.path().join(COLLECTION_EXECUTABLE);
        install_tool(root.path(), b"0.9.3", &job(false)).unwrap();
        // Before the replacement starts, the working version stays.
        assert!(install_tool(root.path(), b"0.9.4", &job(true)).is_err());
        assert_eq!(std::fs::read(&target).unwrap(), b"0.9.3");
        // Once it starts, a late cancellation is ignored and it finishes.
        let late = job(false);
        late.begin_replacing().unwrap();
        late.cancel.store(true, Ordering::Release);
        install_tool(root.path(), b"0.9.4", &late).unwrap();
        assert_eq!(std::fs::read(&target).unwrap(), b"0.9.4");
        assert!(!late.progress.lock().unwrap().cancellable);
    }

    #[test]
    fn cancelled_tool_install_leaves_no_destination() {
        let image = tempfile::tempdir().unwrap();
        let staging = tempfile::tempdir().unwrap();
        let mut changes = Vec::new();
        add_staged_change(
            &mut changes,
            image.path(),
            staging.path(),
            LEGACY_TARGET,
            tool::EXECUTABLE_NAME,
            b"replacement",
        )
        .unwrap();
        let result = install_staged_files(
            image.path(),
            staging.path(),
            changes,
            InstallerScope::ExternalTools,
            &job(true),
        );
        assert!(result.is_err());
        assert!(!image.path().join(LEGACY_TARGET).exists());
    }

    #[test]
    fn legacy_tool_snapshot_is_moved_out_of_the_profile_scope() {
        let root = tempfile::tempdir().unwrap();
        let staging = tempfile::tempdir().unwrap();
        let target = root.path().join(COLLECTION_EXECUTABLE);
        std::fs::create_dir_all(target.parent().unwrap()).unwrap();
        std::fs::write(&target, b"original").unwrap();
        let mut changes = Vec::new();
        add_staged_change(
            &mut changes,
            root.path(),
            staging.path(),
            COLLECTION_EXECUTABLE,
            tool::EXECUTABLE_NAME,
            b"replacement",
        )
        .unwrap();
        let transaction = install_staged_files(
            root.path(),
            staging.path(),
            changes,
            InstallerScope::Profiles,
            &job(false),
        )
        .unwrap();

        migrate_legacy_transactions(root.path(), InstallMode::Collection).unwrap();
        let profiles = FileInstaller::open_existing_scoped(root.path(), InstallerScope::Profiles)
            .unwrap()
            .unwrap();
        assert!(profiles.transactions().unwrap().is_empty());
        drop(profiles);
        let mut tools =
            FileInstaller::open_existing_scoped(root.path(), InstallerScope::ExternalTools)
                .unwrap()
                .unwrap();
        assert_eq!(tools.transactions().unwrap()[0].id, transaction);
        tools
            .rollback(transaction, &mut |_| InstallControl::Continue)
            .unwrap();
        assert_eq!(std::fs::read(target).unwrap(), b"original");
    }

    #[test]
    fn tool_and_optional_assets_keep_independent_recovery_snapshots() {
        let root = tempfile::tempdir().unwrap();
        let tool_staging = tempfile::tempdir().unwrap();
        let asset_staging = tempfile::tempdir().unwrap();
        let mut tool_changes = Vec::new();
        add_staged_change(
            &mut tool_changes,
            root.path(),
            tool_staging.path(),
            COLLECTION_EXECUTABLE,
            tool::EXECUTABLE_NAME,
            b"tool",
        )
        .unwrap();
        let tool_transaction = install_staged_files(
            root.path(),
            tool_staging.path(),
            tool_changes,
            InstallerScope::ExternalTools,
            &job(false),
        )
        .unwrap();
        let asset_path = "Image/melon/assets/audio/example.bin";
        let mut asset_changes = Vec::new();
        add_staged_change(
            &mut asset_changes,
            root.path(),
            asset_staging.path(),
            asset_path,
            "asset.bin",
            b"asset",
        )
        .unwrap();
        let asset_transaction = install_staged_files(
            root.path(),
            asset_staging.path(),
            asset_changes,
            InstallerScope::ExternalAssets,
            &job(false),
        )
        .unwrap();

        let mut assets =
            FileInstaller::open_existing_scoped(root.path(), InstallerScope::ExternalAssets)
                .unwrap()
                .unwrap();
        assets
            .rollback(asset_transaction, &mut |_| InstallControl::Continue)
            .unwrap();
        drop(assets);
        let mut tools =
            FileInstaller::open_existing_scoped(root.path(), InstallerScope::ExternalTools)
                .unwrap()
                .unwrap();
        tools
            .rollback(tool_transaction, &mut |_| InstallControl::Continue)
            .unwrap();
        assert!(!root.path().join(asset_path).exists());
        assert!(!root.path().join(COLLECTION_EXECUTABLE).exists());
    }

    #[test]
    fn asset_scan_rejects_links_and_accepts_a_regular_tree() {
        let selected = tempfile::tempdir().unwrap();
        let assets = selected.path().join("assets");
        std::fs::create_dir_all(assets.join("audio")).unwrap();
        std::fs::write(assets.join("audio/example.bin"), b"asset").unwrap();
        let files = collect_asset_sources(selected.path()).unwrap();
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].relative, "audio/example.bin");
    }

    #[test]
    fn downloaded_asset_archive_is_normalized_and_staged_without_extracting_in_place() {
        let downloads = tempfile::tempdir().unwrap();
        let archive_path = downloads.path().join("KHMelonMix-assets.zip");
        let mut archive = zip::ZipWriter::new(File::create(&archive_path).unwrap());
        archive
            .start_file(
                "download/assets/audio/example.bin",
                zip::write::SimpleFileOptions::default(),
            )
            .unwrap();
        archive.write_all(b"asset").unwrap();
        archive.finish().unwrap();

        let source = downloaded_assets(downloads.path()).unwrap();
        let DownloadedAssets::Archive(source_path) = source else {
            panic!("expected an archive");
        };
        let root = tempfile::tempdir().unwrap();
        let staging = tempfile::tempdir().unwrap();
        let changes = stage_archive_assets(
            InstallMode::Collection,
            root.path(),
            &source_path,
            staging.path(),
            &job(false),
        )
        .unwrap();
        assert_eq!(changes.len(), 1);
        assert_eq!(
            changes[0].destination.as_path(),
            Path::new("Image/melon/assets/audio/example.bin")
        );
        assert_eq!(
            std::fs::read(staging.path().join("asset-staging/audio/example.bin")).unwrap(),
            b"asset"
        );
        assert!(
            !root
                .path()
                .join("Image/melon/assets/audio/example.bin")
                .exists()
        );
    }

    #[test]
    fn downloaded_asset_archive_rejects_unsafe_paths() {
        let temp = tempfile::tempdir().unwrap();
        let archive_path = temp.path().join("assets.zip");
        let mut archive = zip::ZipWriter::new(File::create(&archive_path).unwrap());
        archive
            .start_file(
                "../assets/example.bin",
                zip::write::SimpleFileOptions::default(),
            )
            .unwrap();
        archive.write_all(b"asset").unwrap();
        archive.finish().unwrap();
        assert!(collect_archive_asset_sources(&archive_path).is_err());
    }

    #[test]
    fn release_metadata_requires_an_exact_official_asset_and_digest() {
        let version = "9.8.7";
        let expected_url = format!(
            "https://github.com/vitor251093/KHMelonMix/releases/download/v{version}/{RELEASE_ASSET_NAME}"
        );
        let release = || GithubRelease {
            tag_name: format!("v{version}"),
            html_url: format!("https://github.com/vitor251093/KHMelonMix/releases/tag/v{version}"),
            assets: vec![GithubAsset {
                name: RELEASE_ASSET_NAME.into(),
                size: 123,
                digest: Some(format!("sha256:{}", "a".repeat(64))),
                browser_download_url: expected_url.clone(),
            }],
        };
        let accepted = validate_release_metadata(release()).unwrap();
        assert_eq!(accepted.version, version);
        assert_eq!(accepted.url, expected_url);

        let mut missing_digest = release();
        missing_digest.assets[0].digest = None;
        assert!(validate_release_metadata(missing_digest).is_err());

        let mut redirected = release();
        redirected.assets[0].browser_download_url = "https://example.com/tool.zip".into();
        assert!(validate_release_metadata(redirected).is_err());
    }
}
