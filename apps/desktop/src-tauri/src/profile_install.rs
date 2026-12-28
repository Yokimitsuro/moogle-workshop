//! Desktop orchestration. Cooperative cancellation, durable engine journals.
use super::{LibraryWrite, app_library_store};
use crate::approved_code::{ApprovedCode, Review, ReviewedMod, external_code};
use moogle_adapter_api::{AdapterError, ContentProvider};
use moogle_adapter_kh1_pc::lua_backend;
use moogle_adapter_kh1_pc::{
    BBS_GAME, BbsPcAdapter, DDD_EDITION, DDD_GAME, DddPcAdapter, EDITION, GAME, KH2_GAME,
    Kh1PcAdapter, Kh2PcAdapter, OriginalAssetProvider, PreparedPcHdBuild, RECOM_GAME,
    RecomPcAdapter,
};
use moogle_adapter_unreal_pak::{
    BBS_02_GAME, KH3_GAME, UnrealPakAdapter, edition_for_game as unreal_edition_for_game,
};
use moogle_domain::{ContentRef, Digest, InstallationId, PatchPlan, ProfileId, TransactionId};
use moogle_mod_package::{ModPackage, PackageLimits};
use moogle_profile_planner::{package_record, prepare_profile_plan_with_progress};
use moogle_transaction::{
    FileInstaller, InstallControl, InstallEvent, StagedBuild, TransactionState,
};
use serde::Serialize;
use sha2::{Digest as _, Sha256};
use std::io::Write;
use std::path::Path;
#[cfg(any(windows, test))]
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicU8, Ordering},
};
use tauri::Manager;

type Result<T> = std::result::Result<T, String>;

#[derive(Debug, Serialize)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum Preparation {
    Ready,
    LuaConsent {
        key: String,
        version: String,
        #[serde(rename = "panaceaVersion")]
        panacea_version: Option<String>,
        #[serde(rename = "installPanacea")]
        install_panacea: bool,
        mods: Vec<ReviewedMod>,
        #[serde(rename = "loaderChanged")]
        loader_changed: bool,
        #[serde(rename = "existingRuntime")]
        existing_runtime: bool,
        #[serde(rename = "replacementFiles")]
        replacement_files: Vec<String>,
    },
}
#[cfg(test)]
#[path = "profile_install_tests.rs"]
mod pipeline_tests;
#[path = "profile_play.rs"]
pub(crate) mod play;
#[cfg(test)]
#[path = "profile_speed_tests.rs"]
mod speed_tests;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    operation_id: String,
    phase: String,
    completed: u64,
    total: u64,
    entry: u64,
    entries: u64,
    cancellable: bool,
}
struct Job {
    operation_id: String,
    /// Controls cooperative work cancellation before the first game write.
    cancellation: AtomicU8,
    /// Independently prevents the final game-launch hand-off. This remains
    /// open while mandatory rollback is running, so Cancel can dismiss the UI
    /// without ever starting the game after a late request.
    launch_cancellation: AtomicU8,
    progress: Mutex<Progress>,
    stream_completed: Mutex<(String, u64)>,
}
const CANCELLATION_OPEN: u8 = 0;
const CANCELLATION_REQUESTED: u8 = 1;
const CANCELLATION_SEALED: u8 = 2;
#[derive(Default)]
pub struct Jobs(Mutex<Option<Arc<Job>>>);
impl Jobs {
    pub fn busy(&self) -> bool {
        self.0.lock().map_or(true, |v| v.is_some())
    }
}
impl Job {
    fn new(operation_id: String, cancellable: bool) -> Self {
        Self {
            operation_id: operation_id.clone(),
            cancellation: AtomicU8::new(if cancellable {
                CANCELLATION_OPEN
            } else {
                CANCELLATION_SEALED
            }),
            launch_cancellation: AtomicU8::new(CANCELLATION_OPEN),
            progress: Mutex::new(Progress {
                operation_id,
                phase: "checking".into(),
                completed: 0,
                total: 0,
                entry: 0,
                entries: 0,
                cancellable,
            }),
            stream_completed: Mutex::new((String::new(), 0)),
        }
    }

    fn cancellation_requested(&self) -> bool {
        self.cancellation.load(Ordering::Acquire) == CANCELLATION_REQUESTED
    }

    /// Atomically accepts cancellation while the operation is still read-only.
    /// This never waits for the progress mutex, so a fast stream of progress
    /// callbacks cannot starve the UI command that requests cancellation.
    fn request_cancellation(&self) -> bool {
        match self.cancellation.compare_exchange(
            CANCELLATION_OPEN,
            CANCELLATION_REQUESTED,
            Ordering::AcqRel,
            Ordering::Acquire,
        ) {
            Ok(_) | Err(CANCELLATION_REQUESTED) => true,
            Err(_) => false,
        }
    }

    fn request_launch_cancellation(&self) -> bool {
        match self.launch_cancellation.compare_exchange(
            CANCELLATION_OPEN,
            CANCELLATION_REQUESTED,
            Ordering::AcqRel,
            Ordering::Acquire,
        ) {
            Ok(_) | Err(CANCELLATION_REQUESTED) => true,
            Err(_) => false,
        }
    }

    /// Requests both an early cooperative stop and suppression of the final
    /// launch. A rollback that has already started must finish, but the request
    /// is still accepted while the launch hand-off remains open.
    fn request_stop(&self) -> bool {
        let launch = self.request_launch_cancellation();
        let work = self.request_cancellation();
        launch || work
    }

    /// Closes the last read-only cancellation boundary. A request that won the
    /// race is observed before any destination can be restored or launched.
    fn seal_cancellation(&self) -> bool {
        match self.cancellation.compare_exchange(
            CANCELLATION_OPEN,
            CANCELLATION_SEALED,
            Ordering::AcqRel,
            Ordering::Acquire,
        ) {
            Ok(_) | Err(CANCELLATION_SEALED) => true,
            Err(CANCELLATION_REQUESTED) => false,
            Err(_) => false,
        }
    }

    fn seal_launch(&self) -> bool {
        match self.launch_cancellation.compare_exchange(
            CANCELLATION_OPEN,
            CANCELLATION_SEALED,
            Ordering::AcqRel,
            Ordering::Acquire,
        ) {
            Ok(_) | Err(CANCELLATION_SEALED) => true,
            Err(CANCELLATION_REQUESTED) => false,
            Err(_) => false,
        }
    }

    fn force_seal_cancellation(&self) {
        self.cancellation
            .store(CANCELLATION_SEALED, Ordering::Release);
    }

    fn reopen_cancellation(&self) {
        self.cancellation
            .store(CANCELLATION_OPEN, Ordering::Release);
        self.set_cancellable(true);
    }

    fn set_cancellable(&self, cancellable: bool) {
        if cancellable {
            let _ = self.cancellation.compare_exchange(
                CANCELLATION_SEALED,
                CANCELLATION_OPEN,
                Ordering::AcqRel,
                Ordering::Acquire,
            );
        } else if !self.cancellation_requested() {
            self.force_seal_cancellation();
        }
        if let Ok(mut progress) = self.progress.lock() {
            progress.cancellable = cancellable;
        }
    }

    fn begin_work(&self, entries: usize, total: u64) {
        if let Ok(mut stream_completed) = self.stream_completed.lock() {
            *stream_completed = (String::new(), 0);
        }
        if let Ok(mut progress) = self.progress.lock() {
            progress.entry = 0;
            progress.entries = entries as u64;
            progress.completed = 0;
            progress.total = total;
        }
    }

    fn end_work(&self) {
        if let Ok(mut stream_completed) = self.stream_completed.lock() {
            *stream_completed = (String::new(), 0);
        }
        if let Ok(mut progress) = self.progress.lock() {
            progress.entry = 0;
            progress.entries = 0;
        }
    }

    fn report(&self, phase: &str, completed: u64, total: u64) -> bool {
        if let Ok(mut stream_completed) = self.stream_completed.lock() {
            *stream_completed = (String::new(), 0);
        }
        if let Ok(mut progress) = self.progress.lock() {
            progress.phase = phase.into();
            progress.completed = completed;
            progress.total = total;
            if phase == "restoring" {
                progress.cancellable = false;
            }
        }
        !self.cancellation_requested()
    }

    fn stream_delta(&self, phase: &str, completed: u64) -> u64 {
        if let Ok(mut previous) = self.stream_completed.lock() {
            let delta = if previous.0 == phase && completed >= previous.1 {
                completed - previous.1
            } else {
                completed
            };
            *previous = (phase.into(), completed);
            delta
        } else {
            0
        }
    }

    fn report_work(&self, phase: &str, completed: u64, _total: u64) -> bool {
        let delta = self.stream_delta(phase, completed);
        if let Ok(mut progress) = self.progress.lock() {
            progress.phase = phase.into();
            if progress.total > 0 {
                progress.completed = progress.completed.saturating_add(delta).min(progress.total);
            } else {
                // Preparation contains a variable number of heterogeneous
                // streams, so keep one monotonically increasing counter rather
                // than presenting each file as a new overall percentage.
                progress.completed = progress.completed.saturating_add(delta);
                progress.total = 0;
            }
        }
        !self.cancellation_requested()
    }

    fn report_bytes(&self, phase: &str, entry: usize, completed: u64, total: u64) -> bool {
        let delta = self.stream_delta(phase, completed);
        if let Ok(mut progress) = self.progress.lock() {
            // `restore-ready` is the last read-only rollback checkpoint. The
            // atomic gate decides whether cancellation or restoration won,
            // without making the UI command contend on this progress lock.
            if phase == "restore-ready" {
                if !self.seal_cancellation() {
                    return false;
                }
                progress.cancellable = false;
            }
            progress.phase = phase.into();
            if progress.entries > 0 && progress.total > 0 {
                progress.completed = progress.completed.saturating_add(delta).min(progress.total);
            } else {
                progress.completed = completed;
                progress.total = total;
            }
            progress.entry = Self::display_entry(phase, entry, progress.entries);
            if phase == "restoring" {
                progress.cancellable = false;
            }
        }
        !self.cancellation_requested()
    }

    fn report_boundary(&self, phase: &str, entry: usize) -> bool {
        if let Ok(mut progress) = self.progress.lock() {
            progress.phase = phase.into();
            progress.entry = Self::display_entry(phase, entry, progress.entries);
            if phase == "restoring" {
                progress.cancellable = false;
            }
        }
        !self.cancellation_requested()
    }

    fn display_entry(phase: &str, entry: usize, entries: u64) -> u64 {
        if phase == "restoring" && entries > 0 {
            entries.saturating_sub(entry as u64)
        } else {
            entry as u64 + 1
        }
    }
    fn event(&self, event: InstallEvent) -> InstallControl {
        if matches!(event, InstallEvent::State(TransactionState::Committing)) {
            // The journal has recorded commit intent, but no destination has
            // been replaced yet. Whichever side wins this atomic boundary is
            // authoritative: an accepted request stops before the first game
            // write, while a sealed job can no longer pretend to cancel.
            let continue_commit = self.seal_cancellation();
            if continue_commit {
                self.set_cancellable(false);
            }
            self.report_boundary("committing", 0);
            return if continue_commit {
                InstallControl::Continue
            } else {
                InstallControl::Cancel
            };
        }
        if matches!(event, InstallEvent::State(TransactionState::RollingBack)) {
            self.force_seal_cancellation();
        }
        let keep = match event {
            InstallEvent::Bytes {
                phase,
                entry,
                completed,
                total,
            } => self.report_bytes(phase, entry, completed, total),
            InstallEvent::State(TransactionState::RollingBack) => {
                self.report_boundary("restoring", 0)
            }
            InstallEvent::State(TransactionState::Committed) => self.report_terminal("committed"),
            InstallEvent::State(TransactionState::RolledBack) => self.report_terminal("restoring"),
            InstallEvent::State(state) => {
                self.report_boundary(&format!("{state:?}").to_lowercase(), 0)
            }
            InstallEvent::BeforeRestore(entry) | InstallEvent::AfterRestore(entry) => {
                self.report_boundary("restoring", entry)
            }
            InstallEvent::BeforeReplace(entry) | InstallEvent::AfterReplace(entry) => {
                self.report_boundary("committing", entry)
            }
        };
        if keep {
            InstallControl::Continue
        } else {
            InstallControl::Cancel
        }
    }

    fn report_terminal(&self, phase: &str) -> bool {
        if let Ok(mut progress) = self.progress.lock() {
            progress.phase = phase.into();
            if progress.entries > 0 {
                progress.entry = progress.entries;
                progress.completed = progress.total;
            }
        }
        !self.cancellation_requested()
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

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    transactions: Vec<Transaction>,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Transaction {
    id: TransactionId,
    state: TransactionState,
    files: Vec<String>,
}

pub fn status(root: &Path) -> Result<Status> {
    let Some(installer) = FileInstaller::open_existing(root).map_err(|e| e.to_string())? else {
        return Ok(Status {
            transactions: vec![],
        });
    };
    let transactions = installer
        .transactions()
        .map_err(|e| e.to_string())?
        .into_iter()
        .filter(|j| j.state() != TransactionState::RolledBack)
        .map(|j| Transaction {
            id: j.id,
            state: j.state(),
            files: j
                .entries
                .iter()
                .map(|e| e.destination.as_path().to_string_lossy().into_owned())
                .collect(),
        })
        .collect();
    Ok(Status { transactions })
}

/// A recovery journal is authoritative even if the mod/profile was deleted.
pub fn ensure_launchable(root: &Path) -> Result<()> {
    if status(root)?
        .transactions
        .iter()
        .any(|t| t.state != TransactionState::Committed)
    {
        return Err(
            "Restore the interrupted installation before launching any game in this collection."
                .into(),
        );
    }
    Ok(())
}

#[tauri::command]
pub async fn profile_install_status(root: String) -> Result<Status> {
    tauri::async_runtime::spawn_blocking(move || status(Path::new(&root)))
        .await
        .map_err(|e| e.to_string())?
}
#[tauri::command]
pub fn profile_install_progress(jobs: tauri::State<'_, Jobs>) -> Result<Option<Progress>> {
    let slot = jobs.0.lock().map_err(|e| e.to_string())?;
    slot.as_ref()
        .map(|j| {
            j.progress
                .lock()
                .map(|p| p.clone())
                .map_err(|e| e.to_string())
        })
        .transpose()
}
#[tauri::command]
pub fn cancel_profile_install(jobs: tauri::State<'_, Jobs>, operation_id: String) -> Result<()> {
    let slot = jobs.0.lock().map_err(|e| e.to_string())?;
    let job = slot.as_ref().ok_or("No installation is running")?;
    if job.operation_id != operation_id {
        return Err("Operation changed".into());
    }
    if !job.request_stop() {
        return Err("The game is already starting".into());
    }
    // Progress is advisory. Never make the cancellation command wait behind a
    // worker that is publishing frequent byte updates.
    if let Ok(mut progress) = job.progress.try_lock() {
        progress.phase = "cancelling".into();
        progress.cancellable = false;
    }
    Ok(())
}

#[tauri::command]
pub async fn run_profile_install(
    app: tauri::AppHandle,
    root: String,
    profile_id: Option<String>,
    language: String,
    restore: bool,
    confirmed: bool,
    operation_id: String,
) -> Result<Status> {
    if app.state::<super::khmelonmix::Jobs>().busy() {
        return Err("A KHMelonMix operation is already running.".into());
    }
    if !confirmed {
        return Err(
            "Confirm the installation folder, close the game and pause game updates first.".into(),
        );
    }
    operation_id
        .parse::<TransactionId>()
        .map_err(|e| e.to_string())?;
    let job = Arc::new(Job::new(operation_id, !restore));
    {
        let jobs = app.state::<Jobs>();
        let mut slot = jobs.0.lock().map_err(|e| e.to_string())?;
        if slot.is_some() {
            return Err("An installation is already running.".into());
        }
        *slot = Some(job.clone());
    }
    let running = Running(app.clone());
    tauri::async_runtime::spawn_blocking(move || {
        let _running = running;
        let root = Path::new(&root);
        require_stopped_clients(root)?;
        let steam = moogle_store_steam::ensure_installation_idle(root)?;
        let mut guard = || {
            require_stopped_clients(root)?;
            if moogle_store_steam::ensure_installation_idle(root)? != steam {
                return Err(
                    "Steam changed the installation metadata. No further changes will be applied."
                        .into(),
                );
            }
            Ok(())
        };
        if restore {
            restore_originals_for_job(root, &job)?;
        } else {
            let profile = profile_id
                .ok_or("Select a profile first")?
                .parse::<ProfileId>()
                .map_err(|e| e.to_string())?;
            let library_write = app.state::<LibraryWrite>();
            let _guard = library_write.lock().map_err(|e| e.to_string())?;
            let library = app_library_store(&app)?.load().map_err(|e| e.to_string())?;
            let stage = app
                .path()
                .app_cache_dir()
                .map_err(|e| e.to_string())?
                .join("pc-hd-staging");
            std::fs::create_dir_all(&stage).map_err(|e| e.to_string())?;
            apply(&library, profile, root, &language, &stage, &job, &mut guard)?;
        }
        status(root)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Opens the recovery data of the profiles, if there is any. Another mod manager
/// may have rewritten the runtime settings since they were installed.
fn profile_installer(root: &Path) -> Result<Option<FileInstaller>> {
    let mut installer = FileInstaller::open_existing(root).map_err(|error| error.to_string())?;
    if let Some(installer) = &mut installer {
        installer.set_shared_files(lua_backend::shared_file);
    }
    Ok(installer)
}

fn restore_originals(
    root: &Path,
    observer: &mut dyn FnMut(InstallEvent) -> InstallControl,
) -> Result<()> {
    let Some(mut installer) = profile_installer(root)? else {
        return Ok(());
    };
    // Incomplete transactions first. Committed snapshots are restored before switching.
    installer.recover(observer).map_err(|e| e.to_string())?;
    for journal in installer.transactions().map_err(|e| e.to_string())? {
        if journal.state() == TransactionState::Committed {
            installer
                .rollback(journal.id, observer)
                .map_err(|e| e.to_string())?;
        }
    }
    installer
        .prune_rolled_back()
        .map_err(|e| format!("Original files were restored, but recovery cleanup failed: {e}"))?;
    Ok(())
}

fn restore_originals_for_job(root: &Path, job: &Job) -> Result<()> {
    let (entries, total, cancellable) = if let Some(installer) = profile_installer(root)? {
        let mut entries = 0_usize;
        let mut total = 0_u64;
        let mut cancellable = true;
        let mut found = false;
        for journal in installer
            .transactions()
            .map_err(|error| error.to_string())?
        {
            if journal.state() == TransactionState::RolledBack {
                continue;
            }
            found = true;
            cancellable &= journal.state() == TransactionState::Committed;
            let (transaction_entries, transaction_total) = installer
                .estimated_rollback_work(journal.id)
                .map_err(|error| error.to_string())?;
            entries = entries
                .checked_add(transaction_entries)
                .ok_or("Installation progress entry count overflow")?;
            total = total
                .checked_add(transaction_total)
                .ok_or("Installation progress byte count overflow")?;
        }
        (entries, total, found && cancellable)
    } else {
        (0, 0, false)
    };
    if !cancellable && job.cancellation_requested() {
        return Err("Preparation cancelled before recovery started.".into());
    }
    job.set_cancellable(cancellable);
    job.begin_work(entries, total);
    let result = restore_originals(root, &mut |event| job.event(event));
    job.end_work();
    result
}

fn estimated_install_work(root: &Path, build: &StagedBuild) -> Result<(usize, u64)> {
    let mut total = 0_u64;
    for change in &build.changes {
        let source = build.staging_root.join(change.staged_path.as_path());
        let source_metadata = std::fs::symlink_metadata(&source).map_err(|error| {
            format!(
                "Could not inspect staged output '{}': {error}",
                source.display()
            )
        })?;
        if !source_metadata.is_file() || source_metadata.file_type().is_symlink() {
            return Err(format!(
                "Staged output is not a regular file: {}",
                source.display()
            ));
        }
        let new_bytes = source_metadata.len();
        let old_bytes = if change.original_digest.is_some() {
            let target = root.join(change.destination.as_path());
            let metadata = std::fs::symlink_metadata(&target).map_err(|error| {
                format!(
                    "Could not inspect installation file '{}': {error}",
                    target.display()
                )
            })?;
            if !metadata.is_file() || metadata.file_type().is_symlink() {
                return Err(format!(
                    "Installation target is not a regular file: {}",
                    target.display()
                ));
            }
            metadata.len()
        } else {
            0
        };
        total = total
            .checked_add(
                new_bytes
                    .checked_mul(8)
                    .ok_or("Installation progress byte count overflow")?,
            )
            .and_then(|value| {
                old_bytes
                    .checked_mul(5)
                    .and_then(|part| value.checked_add(part))
            })
            .ok_or("Installation progress byte count overflow")?;
    }
    Ok((build.changes.len(), total))
}

fn has_managed_container_snapshot(root: &Path) -> Result<bool> {
    let Some(installer) = FileInstaller::open_existing(root).map_err(|error| error.to_string())?
    else {
        return Ok(false);
    };
    Ok(installer
        .transactions()
        .map_err(|error| error.to_string())?
        .into_iter()
        .filter(|journal| journal.state() != TransactionState::RolledBack)
        .flat_map(|journal| journal.entries)
        .any(|entry| {
            entry
                .destination
                .as_path()
                .extension()
                .and_then(|extension| extension.to_str())
                .is_some_and(|extension| {
                    extension.eq_ignore_ascii_case("hed") || extension.eq_ignore_ascii_case("pkg")
                })
        }))
}

struct Packages(Vec<ModPackage>);
impl ContentProvider for Packages {
    fn copy_to(
        &self,
        content: &ContentRef,
        output: &mut dyn Write,
    ) -> std::result::Result<(), AdapterError> {
        self.0
            .iter()
            .find(|p| p.manifest().id == content.package)
            .ok_or_else(|| AdapterError::Other("Resolved package missing".into()))?
            .copy_content_to(content, output)
            .map_err(|e| AdapterError::Other(e.to_string()))
    }
}

enum PcAdapter {
    Kh1(Kh1PcAdapter),
    Recom(RecomPcAdapter),
    Kh2(Kh2PcAdapter),
    Bbs(BbsPcAdapter),
    Ddd(DddPcAdapter),
}

impl PcAdapter {
    fn open(
        game: &str,
        root: &Path,
        language: &str,
        id: InstallationId,
        observer: &mut moogle_adapter_kh1_pc::Observer<'_>,
    ) -> Result<Self> {
        match game {
            GAME => Kh1PcAdapter::open(root, language, id, observer)
                .map(Self::Kh1)
                .map_err(|error| error.to_string()),
            RECOM_GAME => RecomPcAdapter::open(root, language, id, observer)
                .map(Self::Recom)
                .map_err(|error| error.to_string()),
            KH2_GAME => Kh2PcAdapter::open(root, language, id, observer)
                .map(Self::Kh2)
                .map_err(|error| error.to_string()),
            BBS_GAME => BbsPcAdapter::open(root, language, id, observer)
                .map(Self::Bbs)
                .map_err(|error| error.to_string()),
            DDD_GAME => DddPcAdapter::open(root, language, id, observer)
                .map(Self::Ddd)
                .map_err(|error| error.to_string()),
            _ => Err("Installing mods for this game is not supported yet.".into()),
        }
    }

    fn fingerprint(&self) -> &str {
        match self {
            Self::Kh1(adapter) => adapter.fingerprint(),
            Self::Recom(adapter) => adapter.fingerprint(),
            Self::Kh2(adapter) => adapter.fingerprint(),
            Self::Bbs(adapter) => adapter.fingerprint(),
            Self::Ddd(adapter) => adapter.fingerprint(),
        }
    }

    fn executable_digest(&self) -> Digest {
        match self {
            Self::Kh1(adapter) => adapter.executable_digest(),
            Self::Recom(adapter) => adapter.executable_digest(),
            Self::Kh2(adapter) => adapter.executable_digest(),
            Self::Bbs(adapter) => adapter.executable_digest(),
            Self::Ddd(adapter) => adapter.executable_digest(),
        }
    }

    fn validate_plan(
        &self,
        plan: &PatchPlan,
        observer: &mut moogle_adapter_kh1_pc::Observer<'_>,
    ) -> Result<()> {
        match self {
            Self::Kh1(adapter) => adapter.validate_plan(plan, observer),
            Self::Recom(adapter) => adapter.validate_plan(plan, observer),
            Self::Kh2(adapter) => adapter.validate_plan(plan, observer),
            Self::Bbs(adapter) => adapter.validate_plan(plan, observer),
            Self::Ddd(adapter) => adapter.validate_plan(plan, observer),
        }
        .map_err(|error| error.to_string())
    }

    fn partition_panacea_overlays(
        &self,
        plan: &PatchPlan,
        prefer_direct_overlays: bool,
        prefer_structured_overlays: bool,
        observer: &mut moogle_adapter_kh1_pc::Observer<'_>,
    ) -> Result<(PatchPlan, Vec<lua_backend::Overlay>)> {
        match self {
            Self::Kh1(adapter) => adapter.partition_panacea_overlays(
                plan,
                prefer_direct_overlays,
                prefer_structured_overlays,
                observer,
            ),
            Self::Recom(adapter) => adapter.partition_panacea_overlays(
                plan,
                prefer_direct_overlays,
                prefer_structured_overlays,
                observer,
            ),
            Self::Kh2(adapter) => adapter.partition_panacea_overlays(
                plan,
                prefer_direct_overlays,
                prefer_structured_overlays,
                observer,
            ),
            Self::Bbs(adapter) => adapter.partition_panacea_overlays(
                plan,
                prefer_direct_overlays,
                prefer_structured_overlays,
                observer,
            ),
            Self::Ddd(adapter) => adapter.partition_panacea_overlays(
                plan,
                prefer_direct_overlays,
                prefer_structured_overlays,
                observer,
            ),
        }
        .map_err(|error| error.to_string())
    }

    fn original_assets(&self) -> &dyn OriginalAssetProvider {
        match self {
            Self::Kh1(adapter) => adapter,
            Self::Recom(adapter) => adapter,
            Self::Kh2(adapter) => adapter,
            Self::Bbs(adapter) => adapter,
            Self::Ddd(adapter) => adapter,
        }
    }

    fn prepare(
        &self,
        plan: &PatchPlan,
        content: &dyn ContentProvider,
        parent: &Path,
        observer: &mut moogle_adapter_kh1_pc::Observer<'_>,
    ) -> Result<PreparedPcHdBuild> {
        match self {
            Self::Kh1(adapter) => adapter.prepare(plan, content, parent, observer),
            Self::Recom(adapter) => adapter.prepare(plan, content, parent, observer),
            Self::Kh2(adapter) => adapter.prepare(plan, content, parent, observer),
            Self::Bbs(adapter) => adapter.prepare(plan, content, parent, observer),
            Self::Ddd(adapter) => adapter.prepare(plan, content, parent, observer),
        }
        .map_err(|error| error.to_string())
    }
}

fn edition_for_game(game: &str) -> Option<&'static str> {
    match game {
        GAME | RECOM_GAME | KH2_GAME | BBS_GAME => Some(EDITION),
        DDD_GAME => Some(DDD_EDITION),
        _ => None,
    }
}

fn apply(
    library: &moogle_library::ModLibrary,
    profile_id: ProfileId,
    root: &Path,
    language: &str,
    stage: &Path,
    job: &Job,
    before_commit: &mut dyn FnMut() -> Result<()>,
) -> Result<()> {
    match apply_with_runtime(
        library,
        profile_id,
        root,
        language,
        stage,
        job,
        before_commit,
        false,
        None, None,
    )? {
        Preparation::Ready => Ok(()),
        Preparation::LuaConsent { .. } => Err("Native runtime installation or external code requires explicit consent. Use Play to review and approve this profile.".into()),
    }
}

#[allow(clippy::too_many_arguments)]
fn apply_with_runtime(
    library: &moogle_library::ModLibrary,
    profile_id: ProfileId,
    root: &Path,
    language: &str,
    stage: &Path,
    job: &Job,
    before_commit: &mut dyn FnMut() -> Result<()>,
    prefer_direct_overlays: bool,
    lua_consent_key: Option<&str>,
    approved: Option<&ApprovedCode>,
) -> Result<Preparation> {
    let profile = library
        .profiles
        .iter()
        .find(|p| p.id == profile_id)
        .ok_or("Profile not found")?;
    let game = profile
        .game
        .as_ref()
        .map(|game| game.as_str())
        .ok_or("Profile has no target game.")?;
    if unreal_edition_for_game(game).is_some() {
        return apply_unreal(library, profile_id, root, stage, job, before_commit);
    }
    let edition = edition_for_game(game).ok_or(
        "Installation currently supports direct PC remastered replacements for KH1, Re:Chain of Memories, KH2, BBS FINAL MIX and Dream Drop Distance only.",
    )?;
    if profile.edition.as_str() != edition {
        return Err("The profile edition does not match the selected game installation.".into());
    }
    if !job.report("checking", 0, 0) {
        return Err("Installation cancelled.".into());
    }
    if !profile.mods.iter().any(|m| m.enabled) {
        before_commit()?;
        restore_originals_for_job(root, job)?;
        return Ok(Preparation::Ready);
    }
    let id =
        if let Some(installer) = FileInstaller::open_existing(root).map_err(|e| e.to_string())? {
            if installer
                .transactions()
                .map_err(|e| e.to_string())?
                .iter()
                .any(|j| {
                    !matches!(
                        j.state(),
                        TransactionState::Committed | TransactionState::RolledBack
                    )
                })
            {
                return Err(
                    "An interrupted installation needs recovery in Settings before playing.".into(),
                );
            }
            installer.installation_id()
        } else {
            InstallationId::new()
        };
    let adapter = PcAdapter::open(game, root, language, id, &mut |e| {
        job.report_work(e.phase, e.completed, e.total)
    })?;
    let prepared = prepare_profile_plan_with_progress(
        library,
        profile_id,
        id,
        &PackageLimits::default(),
        &mut |done, total| job.report("verifying-packages", done, total),
    )
    .map_err(|e| e.to_string())?;
    let outcome = prepared
        .outcome
        .ok_or("Resolve profile compatibility problems before installing.")?;
    let mut packages = Packages(vec![]);
    for selection in &prepared.resolution.ordered {
        let record = library
            .packages
            .iter()
            .find(|r| r.key == selection.package)
            .ok_or("Resolved package missing")?;
        let package =
            ModPackage::open(&record.path, &PackageLimits::default()).map_err(|e| e.to_string())?;
        if package_record(&package) != *record {
            return Err("Package changed since import".into());
        }
        let variant = package
            .manifest()
            .variants
            .iter()
            .find(|v| v.id == selection.variant_id)
            .ok_or("Variant missing")?;
        // Do not trust a UI store label as proof of store/build compatibility.
        if !variant.stores.is_empty() {
            return Err("Store-restricted mods require verified store evidence; this installation has not been authorized.".into());
        }
        if !variant.builds.is_empty() && !variant.builds.iter().any(|b| b == adapter.fingerprint())
        {
            return Err("Mod does not match this installation fingerprint.".into());
        }
        packages.0.push(package);
    }
    let (reviewed_assets, scripts, plugins) =
        lua_backend::partition(&outcome.plan, game).map_err(|e| e.to_string())?;
    // An older native snapshot may contain already-patched HED/PKG files. Keep
    // structured recipes native for that one transition so an overlay is never
    // derived from modified containers. Direct replacements remain safe.
    let prefer_structured_overlays =
        prefer_direct_overlays && !has_managed_container_snapshot(root)?;
    let (asset_plan, overlays) = adapter.partition_panacea_overlays(
        &reviewed_assets,
        prefer_direct_overlays,
        prefer_structured_overlays,
        &mut |event| job.report_work(event.phase, event.completed, event.total),
    )?;
    // A committed selection is reused only while every installed file is intact.
    let mut intact = true;
    let loader_state = if scripts.is_empty() && plugins.is_empty() && overlays.is_empty() {
        None
    } else {
        let mut managed = Vec::new();
        if let Some(installer) = profile_installer(root)? {
            let journals = installer
                .transactions()
                .map_err(|e| e.to_string())?
                .into_iter()
                .filter(|journal| journal.state() == TransactionState::Committed)
                .collect::<Vec<_>>();
            let mut entries = 0_usize;
            let mut total = 0_u64;
            for journal in &journals {
                let (journal_entries, journal_total) = installer
                    .estimated_verify_work(journal.id)
                    .map_err(|e| e.to_string())?;
                entries = entries
                    .checked_add(journal_entries)
                    .ok_or("Installation progress entry count overflow")?;
                total = total
                    .checked_add(journal_total)
                    .ok_or("Installation progress byte count overflow")?;
            }
            if !journals.is_empty() {
                job.begin_work(entries, total);
            }
            for journal in journals {
                let inspection = installer
                    .inspect_committed(journal.id, &mut |e| job.event(e))
                    .map_err(|e| e.to_string())?;
                intact &= inspection.intact;
                managed.extend(lua_backend::managed_originals(inspection));
            }
            if !managed.is_empty() {
                job.report_terminal("verified");
            }
        }
        Some(
            lua_backend::inspect_installation_with_overlays(
                root,
                &managed,
                game,
                !scripts.is_empty(),
                &plugins,
                &overlays,
                &mut |e| job.report_work(e.phase, e.completed, e.total),
            )
            .map_err(|e| e.to_string())?,
        )
    };
    let profile_cache = stage
        .parent()
        .ok_or("Profile staging directory has no parent")?
        .join("pc-hd-profile-cache");
    // Everything that determines the prepared files, and nothing else: another
    // mod manager may rewrite the runtime settings without invalidating them.
    let cache_key = moogle_domain::Digest::new(
        Sha256::digest(
            serde_json::to_vec(&(
                "pc-hd-profile-data-v1",
                game,
                reviewed_assets.operations(),
                asset_plan.operations(),
                overlays
                    .iter()
                    .map(lua_backend::Overlay::destination)
                    .collect::<Vec<_>>(),
                overlays
                    .iter()
                    .any(lua_backend::Overlay::reads_original_files)
                    .then(|| adapter.fingerprint()),
                plugins
                    .iter()
                    .map(|plugin| (&plugin.destination, &plugin.content))
                    .collect::<Vec<_>>(),
            ))
            .map_err(|e| e.to_string())?,
        )
        .into(),
    );
    // Include the verified, ordered content, game, language and executable identity.
    // A renamed profile does not cause rebuilding; toggles/order/content changes do.
    let key = moogle_domain::Digest::new(
        Sha256::digest(
            serde_json::to_vec(&(
                "pc-hd-selection-v11",
                lua_backend::ARCHIVE_SHA256,
                moogle_external_tools::panacea::ARCHIVE_SHA256,
                loader_state.as_ref().map(|state| state.originals()),
                loader_state.as_ref().map(|state| state.runtime_identity()),
                root.canonicalize().map_err(|e| e.to_string())?,
                profile_id,
                game,
                edition,
                prefer_direct_overlays,
                language,
                adapter.executable_digest(),
                outcome.plan.operations(),
            ))
            .map_err(|e| e.to_string())?,
        )
        .into(),
    );
    if let Some(installer) = FileInstaller::open_existing(root).map_err(|e| e.to_string())? {
        let installed = installer
            .transactions()
            .map_err(|e| e.to_string())?
            .into_iter()
            .filter(|j| j.state() == TransactionState::Committed)
            .collect::<Vec<_>>();
        if intact && installed.len() == 1 && installed[0].selection_key == Some(key) {
            let cache_ready = if prefer_direct_overlays
                && loader_state
                    .as_ref()
                    .is_some_and(lua_backend::LoaderState::uses_profile_cache)
            {
                lua_backend::verify_profile_cache(&profile_cache, cache_key, &mut |event| {
                    job.report_work(event.phase, event.completed, event.total)
                })
                .map_err(|error| error.to_string())?
            } else {
                true
            };
            if !cache_ready {
                job.report("rebuilding-profile-cache", 0, 0);
            } else {
                // Native runtime ownership inspection above already verified the committed snapshot.
                if loader_state.is_none() {
                    let (entries, total) = installer
                        .estimated_verify_work(installed[0].id)
                        .map_err(|e| e.to_string())?;
                    job.begin_work(entries, total);
                    installer
                        .verify_committed(installed[0].id, &mut |e| job.event(e))
                        .map_err(|e| e.to_string())?;
                    job.report_terminal("verified");
                }
                before_commit()?;
                return Ok(Preparation::Ready);
            }
        }
    }
    // Reject unsupported/absent targets before restoring the user's current profile.
    adapter
        .validate_plan(&asset_plan, &mut |e| {
            job.report_work(e.phase, e.completed, e.total)
        })
        .map_err(|e| e.to_string())?;
    let mut authorized = Vec::new();
    let backend_files = if scripts.is_empty() && plugins.is_empty() && overlays.is_empty() {
        None
    } else {
        let install_panacea = loader_state
            .as_ref()
            .is_some_and(|state| state.requires_panacea_install());
        let needs_native_consent = !scripts.is_empty() || !plugins.is_empty() || install_panacea;
        let state = loader_state.as_ref().ok_or("Lua review missing")?;
        let code = external_code(game, &scripts, &plugins, state, library);
        let review = Review::new(&code, approved);
        if needs_native_consent
            && !review.approved
            && lua_consent_key != Some(key.to_string().as_str())
        {
            return Ok(Preparation::LuaConsent {
                key: key.to_string(),
                version: lua_backend::VERSION.into(),
                panacea_version: install_panacea
                    .then(|| moogle_external_tools::panacea::VERSION.into()),
                install_panacea,
                existing_runtime: loader_state
                    .as_ref()
                    .is_some_and(|state| state.reuses_existing_runtime()),
                replacement_files: loader_state
                    .as_ref()
                    .map(|state| state.replacement_files())
                    .unwrap_or_default(),
                mods: review.mods,
                loader_changed: review.loader_changed,
            });
        }
        if needs_native_consent {
            authorized = code;
        }
        let mut inputs = lua_backend::BackendInputs::new(&scripts, &plugins, &overlays)
            .with_originals(adapter.original_assets());
        if prefer_direct_overlays {
            inputs = inputs.with_profile_cache(&profile_cache, cache_key);
        }
        let files = if state.requires_panacea_install() {
            let archive =
                crate::panacea_download::load(&stage.join("runtime-cache"), &mut |done, total| {
                    job.report("downloading-panacea", done, total)
                })?;
            let payload = moogle_external_tools::panacea::decode_windows_x86_64(&archive)
                .map_err(|error| error.to_string())?;
            let lua_archive = if scripts.is_empty() {
                None
            } else {
                Some(crate::lua_backend_download::load(
                    &stage.join("runtime-cache"),
                    &mut |done, total| job.report("downloading-lua", done, total),
                )?)
            };
            lua_backend::BackendFiles::prepare_managed_panacea(
                payload,
                lua_archive.as_deref(),
                root,
                game,
                inputs,
                &packages,
                &mut |e| job.report_work(e.phase, e.completed, e.total),
            )
        } else if state.reuses_existing_runtime() {
            lua_backend::BackendFiles::prepare_existing_with_overlays(
                root,
                game,
                inputs,
                &packages,
                &mut |e| job.report_work(e.phase, e.completed, e.total),
            )
        } else {
            let archive = crate::lua_backend_download::load(
                &stage.join("runtime-cache"),
                &mut |done, total| job.report("downloading-lua", done, total),
            )?;
            lua_backend::BackendFiles::prepare_with_overlays(
                &archive,
                root,
                game,
                inputs,
                &packages,
                &mut |e| job.report_work(e.phase, e.completed, e.total),
            )
        };
        Some(files.map_err(|e| e.to_string())?)
    };
    before_commit()?;
    if !status(root)?.transactions.is_empty() {
        restore_originals_for_job(root, job)?;
        job.reopen_cancellation();
    }
    if !job.report("checking", 0, 0) {
        return Err("Installation cancelled; the game will not start.".into());
    }
    // Reopen the original containers after restoration, never stack on patched files.
    let adapter = PcAdapter::open(game, root, language, id, &mut |e| {
        job.report_work(e.phase, e.completed, e.total)
    })?;
    let mut built = adapter
        .prepare(&asset_plan, &packages, stage, &mut |e| {
            job.report_work(e.phase, e.completed, e.total)
        })
        .map_err(|e| e.to_string())?;
    if let Some(files) = backend_files {
        let reviewed = loader_state.as_ref().ok_or("Lua review missing")?;
        built = built
            .with_lua_backend_and_overlays(files, reviewed, &mut |e| {
                job.report_work(e.phase, e.completed, e.total)
            })
            .map_err(|e| e.to_string())?;
    }
    if built.build().changes.is_empty() {
        return Ok(Preparation::Ready);
    }
    if !job.report("checking", 0, 0) {
        return Err("Installation cancelled before game writes.".into());
    }
    before_commit()?;
    let (entries, total) = estimated_install_work(root, built.build())?;
    job.begin_work(entries, total);
    let process_error = Mutex::new(None);
    let transaction = built
        .install(
            &mut |e| job.report_work(e.phase, e.completed, e.total),
            &mut |event| {
                if matches!(event, InstallEvent::BeforeReplace(_))
                    && let Err(error) = before_commit()
                {
                    *process_error.lock().expect("local error mutex") = Some(error);
                    return InstallControl::Cancel;
                }
                job.event(event)
            },
        )
        .map_err(|e| {
            let error = process_error.into_inner().unwrap_or_default();
            error.map_or_else(|| e.to_string(), |reason| format!("{reason} — {e}"))
        })?;
    FileInstaller::open_existing(root)
        .map_err(|e| e.to_string())?
        .ok_or("Committed journal missing")?
        .remember_selection(transaction, key)
        .map_err(|e| e.to_string())?;
    if let Some(approved) = approved {
        // The game is ready. If this cannot be saved, the next change asks again.
        let _ = approved.remember(&authorized);
    }
    if prefer_direct_overlays && profile_cache.is_dir() {
        // The switch is complete. Old prepared files only cost disk space, so
        // a failure here is retried by the next switch.
        let _ = lua_backend::prune_profile_caches(&profile_cache);
    }
    Ok(Preparation::Ready)
}

fn apply_unreal(
    library: &moogle_library::ModLibrary,
    profile_id: ProfileId,
    root: &Path,
    stage: &Path,
    job: &Job,
    before_commit: &mut dyn FnMut() -> Result<()>,
) -> Result<Preparation> {
    let profile = library
        .profiles
        .iter()
        .find(|profile| profile.id == profile_id)
        .ok_or("Profile not found")?;
    let game = profile
        .game
        .as_ref()
        .map(|game| game.as_str())
        .ok_or("Profile has no target game.")?;
    let edition = unreal_edition_for_game(game)
        .ok_or("Installing Unreal PAK profiles for this game is not supported.")?;
    if profile.edition.as_str() != edition {
        return Err("The profile edition does not match the selected game installation.".into());
    }
    if !job.report("checking", 0, 0) {
        return Err("Installation cancelled.".into());
    }
    if !profile.mods.iter().any(|mod_entry| mod_entry.enabled) {
        before_commit()?;
        restore_originals_for_job(root, job)?;
        return Ok(Preparation::Ready);
    }
    let id =
        if let Some(installer) = FileInstaller::open_existing(root).map_err(|e| e.to_string())? {
            if installer
                .transactions()
                .map_err(|e| e.to_string())?
                .iter()
                .any(|journal| {
                    !matches!(
                        journal.state(),
                        TransactionState::Committed | TransactionState::RolledBack
                    )
                })
            {
                return Err(
                    "An interrupted installation needs recovery in Settings before playing.".into(),
                );
            }
            installer.installation_id()
        } else {
            InstallationId::new()
        };
    let adapter = UnrealPakAdapter::open(game, root, id, &mut |event| {
        job.report_work(event.phase, event.completed, event.total)
    })
    .map_err(|error| error.to_string())?;
    let prepared = prepare_profile_plan_with_progress(
        library,
        profile_id,
        id,
        &PackageLimits::default(),
        &mut |done, total| job.report("verifying-packages", done, total),
    )
    .map_err(|error| error.to_string())?;
    let outcome = prepared
        .outcome
        .ok_or("Resolve profile compatibility problems before installing.")?;
    let mut packages = Packages(Vec::new());
    for selection in &prepared.resolution.ordered {
        let record = library
            .packages
            .iter()
            .find(|record| record.key == selection.package)
            .ok_or("Resolved package missing")?;
        let package = ModPackage::open(&record.path, &PackageLimits::default())
            .map_err(|error| error.to_string())?;
        if package_record(&package) != *record {
            return Err("Package changed since import".into());
        }
        let variant = package
            .manifest()
            .variants
            .iter()
            .find(|variant| variant.id == selection.variant_id)
            .ok_or("Variant missing")?;
        if !variant.stores.is_empty() {
            return Err("Store-restricted mods require verified store evidence; this installation has not been authorized.".into());
        }
        if !variant.builds.is_empty()
            && !variant
                .builds
                .iter()
                .any(|build| build == adapter.fingerprint())
        {
            return Err("Mod does not match this installation fingerprint.".into());
        }
        packages.0.push(package);
    }
    let key = Digest::new(
        Sha256::digest(
            serde_json::to_vec(&(
                "unreal-pak-selection-v1",
                root.canonicalize().map_err(|error| error.to_string())?,
                profile_id,
                game,
                edition,
                adapter.executable_digest(),
                outcome.plan.operations(),
            ))
            .map_err(|error| error.to_string())?,
        )
        .into(),
    );
    if let Some(installer) =
        FileInstaller::open_existing(root).map_err(|error| error.to_string())?
    {
        let installed = installer
            .transactions()
            .map_err(|error| error.to_string())?
            .into_iter()
            .filter(|journal| journal.state() == TransactionState::Committed)
            .collect::<Vec<_>>();
        if installed.len() == 1 && installed[0].selection_key == Some(key) {
            let (entries, total) = installer
                .estimated_verify_work(installed[0].id)
                .map_err(|error| error.to_string())?;
            job.begin_work(entries, total);
            installer
                .verify_committed(installed[0].id, &mut |event| job.event(event))
                .map_err(|error| error.to_string())?;
            job.report_terminal("verified");
            before_commit()?;
            return Ok(Preparation::Ready);
        }
    }
    adapter
        .validate_plan(&outcome.plan, &mut |event| {
            job.report_work(event.phase, event.completed, event.total)
        })
        .map_err(|error| error.to_string())?;
    before_commit()?;
    if !status(root)?.transactions.is_empty() {
        restore_originals_for_job(root, job)?;
        job.reopen_cancellation();
    }
    if !job.report("checking", 0, 0) {
        return Err("Installation cancelled; the game will not start.".into());
    }
    let adapter = UnrealPakAdapter::open(game, root, id, &mut |event| {
        job.report_work(event.phase, event.completed, event.total)
    })
    .map_err(|error| error.to_string())?;
    let built = adapter
        .prepare(&outcome.plan, &packages, stage, &mut |event| {
            job.report_work(event.phase, event.completed, event.total)
        })
        .map_err(|error| error.to_string())?;
    if !job.report("checking", 0, 0) {
        return Err("Installation cancelled before game writes.".into());
    }
    before_commit()?;
    let (entries, total) = estimated_install_work(root, built.build())?;
    job.begin_work(entries, total);
    let process_error = Mutex::new(None);
    let transaction = built
        .install(
            &mut |event| job.report_work(event.phase, event.completed, event.total),
            &mut |event| {
                if matches!(event, InstallEvent::BeforeReplace(_))
                    && let Err(error) = before_commit()
                {
                    *process_error.lock().expect("local error mutex") = Some(error);
                    return InstallControl::Cancel;
                }
                job.event(event)
            },
        )
        .map_err(|error| {
            let process_error = process_error.into_inner().unwrap_or_default();
            process_error.map_or_else(|| error.to_string(), |reason| format!("{reason} — {error}"))
        })?;
    FileInstaller::open_existing(root)
        .map_err(|error| error.to_string())?
        .ok_or("Committed journal missing")?
        .remember_selection(transaction, key)
        .map_err(|error| error.to_string())?;
    Ok(Preparation::Ready)
}

/// Games must be stopped. Steam is allowed; its installation metadata is checked separately.
/// The Epic launcher only matters when Steam's manifest does not prove that Steam owns `root`:
/// it updates its own games, never those of another store.
pub(super) fn require_stopped_clients(root: &Path) -> Result<()> {
    #[cfg(windows)]
    {
        let programs = moogle_process_memory::running_programs()
            .map_err(|error| format!("Could not verify that the game is stopped: {error}"))?;
        let steam_owned = matches!(
            moogle_store_steam::ensure_installation_idle(root),
            Ok(Some(_))
        );
        require_closed_games(&programs, steam_owned)
    }
    #[cfg(not(windows))]
    {
        let _ = root;
        Err("Installation on Linux/macOS is gated until game and store-process checks are implemented.".into())
    }
}

#[cfg(any(windows, test))]
fn require_closed_games(programs: &[String], steam_owned: bool) -> Result<()> {
    if programs.is_empty() {
        return Err("No process information available; installation is blocked.".into());
    }
    for name in programs {
        let name = name.to_ascii_lowercase();
        if name.starts_with("kingdom hearts")
            || (!steam_owned
                && (name.starts_with("epicgames") || name.starts_with("epicwebhelper")))
            || name.starts_with("kh_")
            || name == "melonmix.exe"
        {
            return Err(format!(
                "Close {name} before preparing mods. Keep the game closed until preparation finishes. Steam can remain open."
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn process_gate_is_conservative_and_fails_closed() {
        // The idle privileged helper is not the client that requests game updates.
        let check = |names: &[&str], steam_owned| {
            let names = names
                .iter()
                .map(|name| (*name).to_owned())
                .collect::<Vec<_>>();
            require_closed_games(&names, steam_owned)
        };
        assert!(check(&["SteamService.exe"], false).is_ok());
        assert!(check(&["steam.exe", "steamwebhelper.exe", "explorer.exe"], false).is_ok());
        assert!(check(&[], false).is_err() && check(&[], true).is_err());
        for name in [
            "KINGDOM HEARTS FINAL MIX.exe",
            "EpicGamesLauncher.exe",
            "MelonMix.exe",
        ] {
            let names = ["explorer.exe", name];
            assert!(check(&names, false).is_err(), "{name}");
            // Steam ownership only excuses the Epic launcher, never a running game.
            assert_eq!(check(&names, true).is_ok(), name.contains("Epic"), "{name}");
        }
    }
    #[test]
    fn status_never_initializes_or_mutates_an_installation() {
        let dir = tempfile::tempdir().unwrap();
        assert!(status(dir.path()).unwrap().transactions.is_empty());
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    }
    #[test]
    fn cancellation_is_cooperative_and_restore_is_not_cancellable() {
        let job = Job::new("test".into(), true);
        assert!(job.report("staging", 1, 2));
        assert!(job.request_cancellation());
        assert!(!job.report("staging", 2, 2));
        job.event(InstallEvent::State(TransactionState::RollingBack));
        assert!(!job.progress.lock().unwrap().cancellable);
    }

    #[test]
    fn commit_boundary_seals_writes_or_honours_an_accepted_cancellation() {
        let cancelled = Job::new("cancelled".into(), true);
        assert!(cancelled.request_cancellation());
        assert_eq!(
            cancelled.event(InstallEvent::State(TransactionState::Committing)),
            InstallControl::Cancel
        );

        let committed = Job::new("committed".into(), true);
        assert_eq!(
            committed.event(InstallEvent::State(TransactionState::Committing)),
            InstallControl::Continue
        );
        assert!(!committed.request_cancellation());
        assert!(!committed.progress.lock().unwrap().cancellable);
    }

    #[test]
    fn cancellation_request_does_not_wait_for_the_progress_mutex() {
        let job = Arc::new(Job::new("test".into(), true));
        let progress = job.progress.lock().unwrap();
        let request = {
            let job = job.clone();
            std::thread::spawn(move || job.request_cancellation())
        };
        assert!(request.join().unwrap());
        drop(progress);
        assert!(job.cancellation_requested());
        assert!(!job.report("checking", 1, 2));
    }

    #[test]
    fn transaction_progress_counts_forward_while_restore_events_run_in_reverse() {
        let job = Job::new("test".into(), true);
        job.begin_work(3, 300);
        job.event(InstallEvent::BeforeRestore(2));
        assert_eq!(job.progress.lock().unwrap().entry, 1);
        job.event(InstallEvent::Bytes {
            phase: "restoring",
            entry: 2,
            completed: 50,
            total: 100,
        });
        job.event(InstallEvent::AfterRestore(0));
        job.event(InstallEvent::State(TransactionState::RolledBack));
        let progress = job.progress.lock().unwrap();
        assert_eq!(progress.entry, 3);
        assert_eq!((progress.completed, progress.total), (300, 300));
    }

    #[test]
    fn restore_boundary_serializes_accepted_cancellation_before_any_write() {
        let job = Job::new("test".into(), true);
        job.begin_work(1, 100);
        assert!(job.request_cancellation());

        assert_eq!(
            job.event(InstallEvent::Bytes {
                phase: "restore-ready",
                entry: 0,
                completed: 0,
                total: 0,
            }),
            InstallControl::Cancel
        );
        assert!(job.progress.lock().unwrap().cancellable);
    }

    #[test]
    fn restore_boundary_disables_cancellation_before_any_write() {
        let job = Job::new("test".into(), true);
        job.begin_work(1, 100);

        assert_eq!(
            job.event(InstallEvent::Bytes {
                phase: "restore-ready",
                entry: 0,
                completed: 0,
                total: 0,
            }),
            InstallControl::Continue
        );
        let progress = job.progress.lock().unwrap();
        assert_eq!(progress.phase, "restore-ready");
        assert!(!progress.cancellable);
    }

    #[test]
    fn transaction_progress_accumulates_bytes_across_files() {
        let job = Job::new("test".into(), true);
        job.begin_work(2, 300);
        for completed in [0, 50, 100] {
            job.event(InstallEvent::Bytes {
                phase: "staging",
                entry: 0,
                completed,
                total: 100,
            });
        }
        for completed in [0, 100] {
            job.event(InstallEvent::Bytes {
                phase: "staging",
                entry: 1,
                completed,
                total: 200,
            });
        }
        let progress = job.progress.lock().unwrap();
        assert_eq!((progress.completed, progress.total), (200, 300));
        assert_eq!((progress.entry, progress.entries), (2, 2));
    }

    #[test]
    fn transaction_progress_includes_adapter_validation_in_the_global_total() {
        let job = Job::new("test".into(), true);
        job.begin_work(1, 300);
        for completed in [0, 50, 100] {
            assert!(job.report_work("validating", completed, 100));
        }
        for completed in [0, 100, 200] {
            job.event(InstallEvent::Bytes {
                phase: "staging",
                entry: 0,
                completed,
                total: 200,
            });
        }
        let progress = job.progress.lock().unwrap();
        assert_eq!((progress.completed, progress.total), (300, 300));
        assert_eq!((progress.entry, progress.entries), (1, 1));
    }

    #[test]
    fn preparation_progress_never_resets_for_a_new_stream_or_phase() {
        let job = Job::new("test".into(), true);
        for completed in [0, 50, 100] {
            assert!(job.report_work("verifying", completed, 100));
        }
        for completed in [0, 25] {
            assert!(job.report_work("verifying", completed, 25));
        }
        assert!(job.report_work("building", 10, 200));
        let progress = job.progress.lock().unwrap();
        assert_eq!(progress.completed, 135);
        assert_eq!(progress.total, 0);
        assert_eq!(progress.phase, "building");
    }
}
