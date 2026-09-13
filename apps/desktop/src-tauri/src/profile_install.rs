//! Desktop orchestration. Cooperative cancellation, durable engine journals.
use super::{LibraryWrite, app_library_store};
use moogle_adapter_api::{AdapterError, ContentProvider};
use moogle_adapter_kh1_pc::lua_backend;
use moogle_adapter_kh1_pc::{
    BBS_GAME, BbsPcAdapter, DDD_EDITION, DDD_GAME, DddPcAdapter, EDITION, GAME, KH2_GAME,
    Kh1PcAdapter, Kh2PcAdapter, PreparedPcHdBuild, RECOM_GAME, RecomPcAdapter,
};
use moogle_adapter_unreal_pak::{
    BBS_02_GAME, KH3_GAME, UnrealPakAdapter, edition_for_game as unreal_edition_for_game,
};
use moogle_domain::{ContentRef, Digest, InstallationId, PatchPlan, ProfileId, TransactionId};
use moogle_mod_package::{ModPackage, PackageLimits};
use moogle_profile_planner::{package_record, prepare_profile_plan_with_progress};
use moogle_transaction::{FileInstaller, InstallControl, InstallEvent, TransactionState};
use serde::Serialize;
use sha2::{Digest as _, Sha256};
use std::io::Write;
use std::path::Path;
#[cfg(any(windows, test))]
use std::path::PathBuf;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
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
        scripts: Vec<String>,
        plugins: Vec<String>,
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

#[derive(Clone, Debug, Serialize)]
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
        self.0.lock().map_or(true, |v| v.is_some())
    }
}
impl Job {
    fn report(&self, phase: &str, completed: u64, total: u64) -> bool {
        if let Ok(mut progress) = self.progress.lock() {
            progress.phase = phase.into();
            progress.completed = completed;
            progress.total = total;
            if phase == "restoring" {
                progress.cancellable = false;
            }
        }
        !self.cancel.load(Ordering::Acquire)
    }
    fn event(&self, event: InstallEvent) -> InstallControl {
        let keep = match event {
            InstallEvent::Bytes {
                phase,
                completed,
                total,
                ..
            } => self.report(phase, completed, total),
            InstallEvent::State(TransactionState::RollingBack) => self.report("restoring", 0, 0),
            InstallEvent::State(state) => self.report(&format!("{state:?}").to_lowercase(), 0, 0),
            InstallEvent::BeforeRestore(_) | InstallEvent::AfterRestore(_) => {
                self.report("restoring", 0, 0)
            }
            InstallEvent::BeforeReplace(_) | InstallEvent::AfterReplace(_) => {
                self.report("committing", 0, 0)
            }
        };
        if keep {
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
    let progress = job.progress.lock().map_err(|e| e.to_string())?;
    if progress.operation_id != operation_id {
        return Err("Operation changed".into());
    }
    if !progress.cancellable {
        return Err("Restoration must finish before closing".into());
    }
    job.cancel.store(true, Ordering::Release);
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
    let job = Arc::new(Job {
        cancel: AtomicBool::new(false),
        progress: Mutex::new(Progress {
            operation_id,
            phase: "checking".into(),
            completed: 0,
            total: 0,
            cancellable: !restore,
        }),
    });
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
        require_stopped_clients()?;
        let steam = moogle_store_steam::ensure_installation_idle(root)?;
        let mut guard = || {
            require_stopped_clients()?;
            if moogle_store_steam::ensure_installation_idle(root)? != steam {
                return Err(
                    "Steam changed the installation metadata. No further changes will be applied."
                        .into(),
                );
            }
            Ok(())
        };
        if restore {
            restore_originals(root, &mut |event| {
                job.event(event);
                InstallControl::Continue
            })?;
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

fn restore_originals(
    root: &Path,
    observer: &mut dyn FnMut(InstallEvent) -> InstallControl,
) -> Result<()> {
    let Some(mut installer) = FileInstaller::open_existing(root).map_err(|e| e.to_string())? else {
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
    Ok(())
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
        observer: &mut moogle_adapter_kh1_pc::Observer<'_>,
    ) -> Result<(PatchPlan, Vec<lua_backend::Overlay>)> {
        match self {
            Self::Kh1(adapter) => adapter.partition_panacea_overlays(plan, observer),
            Self::Recom(adapter) => adapter.partition_panacea_overlays(plan, observer),
            Self::Kh2(adapter) => adapter.partition_panacea_overlays(plan, observer),
            Self::Bbs(adapter) => adapter.partition_panacea_overlays(plan, observer),
            Self::Ddd(adapter) => adapter.partition_panacea_overlays(plan, observer),
        }
        .map_err(|error| error.to_string())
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
    match apply_with_runtime(library, profile_id, root, language, stage, job, before_commit, None)? {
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
    lua_consent_key: Option<&str>,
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
        restore_originals(root, &mut |event| job.event(event))?;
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
        job.report(e.phase, e.completed, e.total)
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
    let (asset_plan, scripts, plugins) =
        lua_backend::partition(&outcome.plan, game).map_err(|e| e.to_string())?;
    let (asset_plan, overlays) = adapter.partition_panacea_overlays(&asset_plan, &mut |event| {
        job.report(event.phase, event.completed, event.total)
    })?;
    let loader_state = if scripts.is_empty() && plugins.is_empty() && overlays.is_empty() {
        None
    } else {
        let mut managed = Vec::new();
        if let Some(installer) = FileInstaller::open_existing(root).map_err(|e| e.to_string())? {
            for journal in installer.transactions().map_err(|e| e.to_string())? {
                if journal.state() == TransactionState::Committed {
                    installer
                        .verify_committed(journal.id, &mut |e| job.event(e))
                        .map_err(|e| e.to_string())?;
                    managed.extend(journal.entries.into_iter().map(|entry| {
                        (
                            entry.destination.as_path().to_string_lossy().into_owned(),
                            entry.original_digest,
                        )
                    }));
                }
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
                &mut |e| job.report(e.phase, e.completed, e.total),
            )
            .map_err(|e| e.to_string())?,
        )
    };
    // Include the verified, ordered content, game, language and executable identity.
    // A renamed profile does not cause rebuilding; toggles/order/content changes do.
    let key = moogle_domain::Digest::new(
        Sha256::digest(
            serde_json::to_vec(&(
                "pc-hd-selection-v8",
                lua_backend::ARCHIVE_SHA256,
                moogle_external_tools::panacea::ARCHIVE_SHA256,
                loader_state.as_ref().map(|state| state.originals()),
                loader_state.as_ref().map(|state| state.runtime_identity()),
                root.canonicalize().map_err(|e| e.to_string())?,
                profile_id,
                game,
                edition,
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
        if installed.len() == 1 && installed[0].selection_key == Some(key) {
            // Native runtime ownership inspection above already verified the committed snapshot.
            if loader_state.is_none() {
                installer
                    .verify_committed(installed[0].id, &mut |e| job.event(e))
                    .map_err(|e| e.to_string())?;
            }
            before_commit()?;
            return Ok(Preparation::Ready);
        }
    }
    // Reject unsupported/absent targets before restoring the user's current profile.
    adapter
        .validate_plan(&asset_plan, &mut |e| {
            job.report(e.phase, e.completed, e.total)
        })
        .map_err(|e| e.to_string())?;
    let backend_files = if scripts.is_empty() && plugins.is_empty() && overlays.is_empty() {
        None
    } else {
        let install_panacea = loader_state
            .as_ref()
            .is_some_and(|state| state.requires_panacea_install());
        let needs_native_consent = !scripts.is_empty() || !plugins.is_empty() || install_panacea;
        if needs_native_consent && lua_consent_key != Some(key.to_string().as_str()) {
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
                scripts: scripts
                    .iter()
                    .map(|s| format!("{} — {}", s.content.package, s.target))
                    .collect(),
                plugins: plugins
                    .iter()
                    .map(|plugin| format!("{} — {}", plugin.content.package, plugin.target))
                    .collect(),
            });
        }
        let state = loader_state.as_ref().ok_or("Lua review missing")?;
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
                lua_backend::BackendInputs::new(&scripts, &plugins, &overlays),
                &packages,
                &mut |e| job.report(e.phase, e.completed, e.total),
            )
        } else if state.reuses_existing_runtime() {
            lua_backend::BackendFiles::prepare_existing_with_overlays(
                root,
                game,
                lua_backend::BackendInputs::new(&scripts, &plugins, &overlays),
                &packages,
                &mut |e| job.report(e.phase, e.completed, e.total),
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
                lua_backend::BackendInputs::new(&scripts, &plugins, &overlays),
                &packages,
                &mut |e| job.report(e.phase, e.completed, e.total),
            )
        };
        Some(files.map_err(|e| e.to_string())?)
    };
    before_commit()?;
    if !status(root)?.transactions.is_empty() {
        restore_originals(root, &mut |event| job.event(event))?;
        job.progress.lock().map_err(|e| e.to_string())?.cancellable = true;
    }
    if !job.report("checking", 0, 0) {
        return Err("Installation cancelled; the game will not start.".into());
    }
    // Reopen the original containers after restoration, never stack on patched files.
    let adapter = PcAdapter::open(game, root, language, id, &mut |e| {
        job.report(e.phase, e.completed, e.total)
    })?;
    let mut built = adapter
        .prepare(&asset_plan, &packages, stage, &mut |e| {
            job.report(e.phase, e.completed, e.total)
        })
        .map_err(|e| e.to_string())?;
    if let Some(files) = backend_files {
        built = built
            .with_lua_backend_and_overlays(
                files,
                loader_state.as_ref().ok_or("Lua review missing")?,
                &packages,
                &mut |e| job.report(e.phase, e.completed, e.total),
            )
            .map_err(|e| e.to_string())?;
    }
    if built.build().changes.is_empty() {
        return Ok(Preparation::Ready);
    }
    if !job.report("checking", 0, 0) {
        return Err("Installation cancelled before game writes.".into());
    }
    before_commit()?;
    let process_error = Mutex::new(None);
    let transaction = built
        .install(
            &mut |e| job.report(e.phase, e.completed, e.total),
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
        restore_originals(root, &mut |event| job.event(event))?;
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
        job.report(event.phase, event.completed, event.total)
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
            installer
                .verify_committed(installed[0].id, &mut |event| job.event(event))
                .map_err(|error| error.to_string())?;
            before_commit()?;
            return Ok(Preparation::Ready);
        }
    }
    adapter
        .validate_plan(&outcome.plan, &mut |event| {
            job.report(event.phase, event.completed, event.total)
        })
        .map_err(|error| error.to_string())?;
    before_commit()?;
    if !status(root)?.transactions.is_empty() {
        restore_originals(root, &mut |event| job.event(event))?;
        job.progress
            .lock()
            .map_err(|error| error.to_string())?
            .cancellable = true;
    }
    if !job.report("checking", 0, 0) {
        return Err("Installation cancelled; the game will not start.".into());
    }
    let adapter = UnrealPakAdapter::open(game, root, id, &mut |event| {
        job.report(event.phase, event.completed, event.total)
    })
    .map_err(|error| error.to_string())?;
    let built = adapter
        .prepare(&outcome.plan, &packages, stage, &mut |event| {
            job.report(event.phase, event.completed, event.total)
        })
        .map_err(|error| error.to_string())?;
    if !job.report("checking", 0, 0) {
        return Err("Installation cancelled before game writes.".into());
    }
    before_commit()?;
    let process_error = Mutex::new(None);
    let transaction = built
        .install(
            &mut |event| job.report(event.phase, event.completed, event.total),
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
/// Fixed system executable and arguments; no user paths in a shell command.
pub(super) fn require_stopped_clients() -> Result<()> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        use std::process::{Command, Stdio};
        let system =
            std::env::var_os("SystemRoot").ok_or("Windows system directory unavailable")?;
        let output = Command::new(PathBuf::from(system).join("System32/tasklist.exe"))
            .args(["/FO", "CSV", "/NH"])
            .creation_flags(0x08000000)
            .stdin(Stdio::null())
            .output()
            .map_err(|e| e.to_string())?;
        if !output.status.success() || output.stdout.len() > 4 * 1024 * 1024 {
            return Err("Could not verify that the game is stopped.".into());
        }
        stopped_from_tasklist(&String::from_utf8_lossy(&output.stdout))
    }
    #[cfg(not(windows))]
    {
        Err("Installation on Linux/macOS is gated until game and store-process checks are implemented.".into())
    }
}

#[cfg(any(windows, test))]
fn stopped_from_tasklist(output: &str) -> Result<()> {
    let mut count = 0;
    for line in output.lines().filter(|l| !l.trim().is_empty()) {
        let name = line
            .strip_prefix('"')
            .and_then(|s| s.split_once("\",\"").map(|v| v.0))
            .ok_or("Could not read Windows process information; installation is blocked.")?;
        count += 1;
        let name = name.to_ascii_lowercase();
        if name.starts_with("kingdom hearts")
            || name.starts_with("epicgames")
            || name.starts_with("epicwebhelper")
            || name.starts_with("kh_")
            || name == "melonmix.exe"
        {
            return Err(format!(
                "Close {name} before preparing mods. Keep the game closed until preparation finishes. Steam can remain open."
            ));
        }
    }
    if count == 0 {
        return Err("No process information available; installation is blocked.".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn process_gate_is_conservative_and_fails_closed() {
        // The idle privileged helper is not the client that requests game updates.
        assert!(stopped_from_tasklist("\"SteamService.exe\",\"3\"").is_ok());
        assert!(stopped_from_tasklist("\"steam.exe\",\"4\"\n\"steamwebhelper.exe\",\"7\"").is_ok());
        assert!(
            stopped_from_tasklist("\"explorer.exe\",\"3\",\"Console\",\"1\",\"100 K\"").is_ok()
        );
        for value in [
            "",
            "ERROR: denied",
            "\"KINGDOM HEARTS FINAL MIX.exe\",\"5\"",
            "\"EpicGamesLauncher.exe\",\"6\"",
            "\"MelonMix.exe\",\"7\"",
        ] {
            assert!(stopped_from_tasklist(value).is_err(), "{value}");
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
        let job = Job {
            cancel: AtomicBool::new(false),
            progress: Mutex::new(Progress {
                operation_id: "test".into(),
                phase: "checking".into(),
                completed: 0,
                total: 0,
                cancellable: true,
            }),
        };
        assert!(job.report("staging", 1, 2));
        job.cancel.store(true, Ordering::Release);
        assert!(!job.report("staging", 2, 2));
        job.event(InstallEvent::State(TransactionState::RollingBack));
        assert!(!job.progress.lock().unwrap().cancellable);
    }
}
