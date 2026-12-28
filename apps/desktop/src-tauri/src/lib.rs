use moogle_domain::{
    AssetTarget, EditionId, GameId, HostPlatform, InstallationId, ModId, PatchAction, ProfileId,
};
use moogle_installation_pc::{
    CandidateState, ValidationReport, validate_game_executable, validate_product_root,
};
use moogle_library::{ModLibrary, MoveDirection, PackageKey, PackageRecord};
use moogle_library_store::LibraryStore;
use moogle_mod_package::{ModPackage, PackageLimits};
use moogle_product_catalog::{KH_PRODUCTS, game_by_id, product_by_id};
use moogle_profile_planner::{package_record, prepare_profile_plan};
use moogle_profile_resolver::{ProfileResolver, ResolutionReport};
use moogle_repository_import::RepositoryReview;
use moogle_source_download::SourceKind;
use moogle_store_epic::{DiscoveryLimits as EpicLimits, EpicDiscoveryReport, discover_epic_auto};
use moogle_store_steam::{
    DiscoveryLimits as SteamLimits, SteamDiscoveryReport, discover_steam_auto,
};
use semver::Version;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::Manager;

mod approved_code;
mod default_profile;
#[cfg(windows)]
mod game_exit;
mod import_jobs;
mod khmelonmix;
mod lua_backend_download;
mod mod_catalog;
mod mod_presentation;
mod package_copies;
mod panacea_download;
mod pinned_download;
mod plan_preview;
mod profile_install;
mod theme_art;
mod unreal_pak_package;
pub fn run_worker_if_requested() -> bool {
    #[cfg(windows)]
    if game_exit::run_worker_if_requested() {
        return true;
    }
    moogle_lua_runtime::worker::run_if_requested() || import_jobs::run_worker_if_requested()
}
/// Serializes library changes. Play holds this lock while it prepares a profile,
/// so every command that waits for it must be `async`: Tauri runs plain commands
/// on the window thread, where the wait would freeze the application.
type LibraryWrite = Mutex<()>;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct DiscoveryResponse {
    detected_count: usize,
    products: Vec<ProductSlot>,
    warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ProductSlot {
    id: String,
    display_name: String,
    games: Vec<String>,
    installations: Vec<InstallationCandidate>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct InstallationCandidate {
    store: String,
    version: String,
    root: String,
    validation: ValidationDto,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ValidationDto {
    state: String,
    marker: Option<String>,
    issues: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ManualValidationResponse {
    product_id: String,
    display_name: String,
    root: String,
    validation: ValidationDto,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct LaunchResponse {
    product_id: String,
    game_id: String,
    method: String,
    target: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ModSummary {
    id: String,
    version: String,
    name: String,
    authors: Vec<String>,
    path: String,
    variants: Vec<ModVariantSummary>,
    #[serde(skip_serializing_if = "Option::is_none")]
    auto_profile_id: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ModVariantSummary {
    id: String,
    games: Vec<String>,
    editions: Vec<String>,
    operation_count: usize,
    options: Vec<ModOptionSummary>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ModOptionSummary {
    id: String,
    name: String,
    operation_count: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ExternalDownloadResponse {
    kind: String,
    state: String,
    path: String,
    sha256: String,
    size: u64,
    reused: bool,
    verified: bool,
    imported_mod: Option<ModSummary>,
    imported_dependencies: Vec<ModSummary>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ProfileState {
    active_profile: Option<String>,
    profiles: Vec<ProfileSummary>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ProfileSummary {
    id: String,
    name: String,
    product_id: String,
    edition: String,
    game_id: Option<String>,
    mods: Vec<ProfileModSummary>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ProfileModSummary {
    id: String,
    version: String,
    name: String,
    variant_id: String,
    enabled: bool,
    priority: i32,
    options: Vec<ProfileModOptionSummary>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ProfileModOptionSummary {
    id: String,
    name: String,
    operation_count: usize,
    enabled: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct PatchPlanPreview {
    preview_id: String,
    page_size: usize,
    operation_offset: usize,
    conflict_offset: usize,
    operation_count: usize,
    required_staging_bytes: u64,
    verified_packages: usize,
    conflict_count: usize,
    installation_bound: bool,
    operations: Vec<PatchOperationPreview>,
    conflicts: Vec<PatchConflictPreview>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct PatchOperationPreview {
    order: usize,
    source_mod: String,
    action: String,
    target: PlanTargetPreview,
    content_path: Option<String>,
    size: Option<u64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct PatchConflictPreview {
    target: PlanTargetPreview,
    mods: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct PlanTargetPreview {
    kind: String,
    value: String,
}

#[tauri::command(async)]
fn discover_installations() -> DiscoveryResponse {
    let host = current_host();
    let steam = discover_steam_auto(host.clone(), &[], &SteamLimits::default());
    let epic = discover_epic_auto(host, &[], &EpicLimits::default());
    build_discovery_response(&steam, &epic)
}

#[tauri::command(async)]
fn validate_manual_installation(
    product_id: String,
    root: String,
) -> Result<ManualValidationResponse, String> {
    let report =
        validate_product_root(&product_id, Path::new(&root)).map_err(|error| error.to_string())?;
    Ok(ManualValidationResponse {
        product_id: report.product.id.to_owned(),
        display_name: report.product.display_name.to_owned(),
        root: display_path(&report.root),
        validation: validation_dto(&report),
    })
}

#[tauri::command(async)]
fn launch_game(
    app: tauri::AppHandle,
    product_id: String,
    game_id: String,
    root: String,
) -> Result<LaunchResponse, String> {
    if app.state::<profile_install::Jobs>().busy() {
        return Err("Wait for installation or restoration to finish before launching.".into());
    }
    profile_install::ensure_launchable(Path::new(&root))?;
    let executable = validate_game_executable(&product_id, &game_id, Path::new(&root))?;
    start_game_process(&executable)?;
    Ok(LaunchResponse {
        product_id,
        game_id,
        method: "executable".to_owned(),
        target: display_path(&executable),
    })
}

fn start_game_process(executable: &Path) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        let directory = executable
            .parent()
            .ok_or("El ejecutable no tiene carpeta")?;
        let mut child = std::process::Command::new(executable)
            .current_dir(directory)
            .spawn()
            .map_err(|error| format!("No se pudo iniciar el juego: {error}"))?;
        game_exit::watch(child.id(), directory);
        let _ = std::thread::spawn(move || {
            let _ = child.wait();
        });
        Ok(())
    }
    #[cfg(not(target_os = "windows"))]
    {
        Err(format!(
            "Lanzamiento directo con Proton/Wine pendiente de configurar para {}. No se abrirá el launcher de la colección.",
            executable.display()
        ))
    }
}

#[tauri::command(async)]
fn inspect_mod_package(path: String) -> Result<ModSummary, String> {
    let (path, package) = open_local_package(path)?;
    Ok(mod_summary_from_manifest(&path, package.manifest()))
}

#[tauri::command(async)]
fn load_mod_library(app: tauri::AppHandle) -> Result<Vec<ModSummary>, String> {
    let library = app_library_store(&app)?
        .load()
        .map_err(|error| error.to_string())?;
    Ok(library
        .packages
        .iter()
        .map(mod_summary_from_record)
        .collect())
}

#[tauri::command]
async fn import_mod_package(
    app: tauri::AppHandle,
    path: String,
    operation_id: String,
) -> Result<ModSummary, String> {
    tauri::async_runtime::spawn_blocking(move || import_jobs::import_local(app, operation_id, path))
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
async fn inspect_repository_source(
    app: tauri::AppHandle,
    url: String,
    risk_accepted: bool,
    operation_id: String,
) -> Result<RepositoryReview, String> {
    if !risk_accepted {
        return Err("Debes aceptar el aviso antes de descargar el repositorio".into());
    }
    tauri::async_runtime::spawn_blocking(move || import_jobs::inspect(app, operation_id, url))
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
async fn inspect_legacy_archive_source(
    app: tauri::AppHandle,
    path: String,
    operation_id: String,
) -> Result<RepositoryReview, String> {
    tauri::async_runtime::spawn_blocking(move || {
        import_jobs::inspect_archive(app, operation_id, path)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
async fn inspect_legacy_archive_url_source(
    app: tauri::AppHandle,
    url: String,
    risk_accepted: bool,
    operation_id: String,
) -> Result<RepositoryReview, String> {
    if !risk_accepted {
        return Err("Accept the external content warning before downloading the archive.".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        import_jobs::inspect_archive_url(app, operation_id, url)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
async fn inspect_local_pak_source(
    app: tauri::AppHandle,
    path: String,
    operation_id: String,
) -> Result<unreal_pak_package::PakSourceReview, String> {
    tauri::async_runtime::spawn_blocking(move || import_jobs::inspect_pak(app, operation_id, path))
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
async fn import_local_pak_source(
    app: tauri::AppHandle,
    path: String,
    expected_sha256: String,
    selected_game: String,
    risk_accepted: bool,
    operation_id: String,
) -> Result<ExternalDownloadResponse, String> {
    if !risk_accepted {
        return Err("Accept the external content warning before importing the PAK source.".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        import_jobs::import_pak(app, operation_id, path, expected_sha256, selected_game)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
async fn import_reviewed_repository(
    app: tauri::AppHandle,
    token: String,
    selected_game: Option<String>,
    risk_accepted: bool,
    operation_id: String,
) -> Result<ExternalDownloadResponse, String> {
    if !risk_accepted {
        return Err("Debes aceptar el aviso antes de importar".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        import_jobs::import(app, operation_id, token, selected_game)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
async fn download_external_source(
    app: tauri::AppHandle,
    url: String,
    selected_game: Option<String>,
    risk_accepted: bool,
    operation_id: String,
) -> Result<ExternalDownloadResponse, String> {
    if !risk_accepted {
        return Err("Debes aceptar el aviso de contenido externo".into());
    }
    if is_git_repository_url(&url) {
        return Err(
            "Lee primero el mod.yml y confirma el juego antes de importar el repositorio.".into(),
        );
    }
    tauri::async_runtime::spawn_blocking(move || {
        import_jobs::download(app, operation_id, url, selected_game)
    })
    .await
    .map_err(|error| error.to_string())?
}

fn is_git_repository_url(url: &str) -> bool {
    let path = url
        .split(['?', '#'])
        .next()
        .unwrap_or(url)
        .to_ascii_lowercase();
    ![
        ".khmod",
        ".pak",
        ".kh1pcpatch",
        ".kh2pcpatch",
        ".compcpatch",
        ".bbspcpatch",
        ".dddpcpatch",
    ]
    .iter()
    .any(|extension| path.ends_with(extension))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RemoveModResponse {
    mods: Vec<ModSummary>,
    profiles: ProfileState,
}

#[tauri::command(async)]
fn remove_mod_package(
    app: tauri::AppHandle,
    mod_id: String,
    version: String,
    confirmed_profile_ids: Vec<String>,
) -> Result<RemoveModResponse, String> {
    let key = PackageKey {
        mod_id: ModId::new(mod_id).map_err(|error| error.to_string())?,
        version: Version::parse(&version).map_err(|error| error.to_string())?,
    };
    let library_write = app.state::<LibraryWrite>();
    let _write_guard = library_write.lock().map_err(|error| error.to_string())?;
    let store = app_library_store(&app)?;
    let mut library = store.load().map_err(|error| error.to_string())?;
    let mut affected: Vec<String> = library
        .profiles
        .iter()
        .filter(|profile| {
            profile
                .mods
                .iter()
                .any(|selection| selection.package == key)
        })
        .map(|profile| profile.id.to_string())
        .collect();
    let mut confirmed = confirmed_profile_ids;
    affected.sort();
    confirmed.sort();
    if affected != confirmed {
        return Err(
            "Los perfiles vinculados han cambiado. Revisa el aviso y confirma de nuevo.".into(),
        );
    }
    let removed = library
        .remove_package_with_selections(&key)
        .map_err(|error| error.to_string())?;
    store.save(&library).map_err(|error| error.to_string())?;
    // Only the library's own copy goes; the archive the user picked and the installed
    // game files are never deleted. The mod is already removed if this fails.
    if let Ok(packages) = package_copies::folder(&app) {
        package_copies::remove_unused(&packages, &library, &[removed.path]);
    }
    Ok(RemoveModResponse {
        mods: library
            .packages
            .iter()
            .map(mod_summary_from_record)
            .collect(),
        profiles: profile_state(&library),
    })
}

#[tauri::command(async)]
fn load_profile_state(app: tauri::AppHandle) -> Result<ProfileState, String> {
    let library = app_library_store(&app)?
        .load()
        .map_err(|error| error.to_string())?;
    Ok(profile_state(&library))
}

#[tauri::command(async)]
fn create_profile(
    app: tauri::AppHandle,
    game_id: String,
    name: String,
) -> Result<ProfileState, String> {
    let edition = match game_id.as_str() {
        "kh-358-2-days" | "kh-recoded" => {
            EditionId::new("khmelonmix-ds").map_err(|error| error.to_string())?
        }
        _ => {
            let game = game_by_id(&game_id).ok_or_else(|| "Unknown game".to_owned())?;
            let product =
                product_by_id(game.product_id).ok_or_else(|| "Unknown product".to_owned())?;
            EditionId::new(product.edition).map_err(|error| error.to_string())?
        }
    };
    let library_write = app.state::<LibraryWrite>();
    let _write_guard = library_write.lock().map_err(|error| error.to_string())?;
    let store = app_library_store(&app)?;
    let mut library = store.load().map_err(|error| error.to_string())?;
    library
        .create_game_profile(
            name,
            edition,
            GameId::new(&game_id).map_err(|error| error.to_string())?,
        )
        .map_err(|error| error.to_string())?;
    store.save(&library).map_err(|error| error.to_string())?;
    Ok(profile_state(&library))
}

#[tauri::command(async)]
fn rename_profile(
    app: tauri::AppHandle,
    profile_id: String,
    name: String,
) -> Result<ProfileState, String> {
    let id = profile_id
        .parse::<ProfileId>()
        .map_err(|error| error.to_string())?;
    let library_write = app.state::<LibraryWrite>();
    let _write_guard = library_write.lock().map_err(|error| error.to_string())?;
    let store = app_library_store(&app)?;
    let mut library = store.load().map_err(|error| error.to_string())?;
    library
        .rename_profile(id, name)
        .map_err(|error| error.to_string())?;
    store.save(&library).map_err(|error| error.to_string())?;
    Ok(profile_state(&library))
}

#[tauri::command(async)]
fn delete_profile(app: tauri::AppHandle, profile_id: String) -> Result<ProfileState, String> {
    let id = profile_id
        .parse::<ProfileId>()
        .map_err(|error| error.to_string())?;
    let library_write = app.state::<LibraryWrite>();
    let _write_guard = library_write.lock().map_err(|error| error.to_string())?;
    let store = app_library_store(&app)?;
    let mut library = store.load().map_err(|error| error.to_string())?;
    library
        .delete_profile(id)
        .map_err(|error| error.to_string())?;
    store.save(&library).map_err(|error| error.to_string())?;
    Ok(profile_state(&library))
}

#[tauri::command(async)]
fn activate_profile(app: tauri::AppHandle, profile_id: String) -> Result<ProfileState, String> {
    let profile_id = profile_id
        .parse::<ProfileId>()
        .map_err(|error| error.to_string())?;
    let library_write = app.state::<LibraryWrite>();
    let _write_guard = library_write.lock().map_err(|error| error.to_string())?;
    let store = app_library_store(&app)?;
    let mut library = store.load().map_err(|error| error.to_string())?;
    library
        .set_active_profile(profile_id)
        .map_err(|error| error.to_string())?;
    store.save(&library).map_err(|error| error.to_string())?;
    Ok(profile_state(&library))
}

#[tauri::command(async)]
fn assign_profile_mod(
    app: tauri::AppHandle,
    profile_id: String,
    mod_id: String,
    version: String,
    variant_id: String,
) -> Result<ProfileState, String> {
    let profile_id = profile_id
        .parse::<ProfileId>()
        .map_err(|error| error.to_string())?;
    let key = package_key(mod_id, version)?;
    let library_write = app.state::<LibraryWrite>();
    let _write_guard = library_write.lock().map_err(|error| error.to_string())?;
    let store = app_library_store(&app)?;
    let mut library = store.load().map_err(|error| error.to_string())?;
    require_game_profile(&library, profile_id)?;
    default_profile::assign_with_dependencies(&mut library, profile_id, key, &variant_id)?;
    store.save(&library).map_err(|error| error.to_string())?;
    Ok(profile_state(&library))
}

#[tauri::command(async)]
fn unassign_profile_mod(
    app: tauri::AppHandle,
    profile_id: String,
    mod_id: String,
) -> Result<ProfileState, String> {
    let profile_id = profile_id
        .parse::<ProfileId>()
        .map_err(|error| error.to_string())?;
    let mod_id = ModId::new(mod_id).map_err(|error| error.to_string())?;
    let library_write = app.state::<LibraryWrite>();
    let _write_guard = library_write.lock().map_err(|error| error.to_string())?;
    let store = app_library_store(&app)?;
    let mut library = store.load().map_err(|error| error.to_string())?;
    library
        .unassign_mod(profile_id, &mod_id)
        .map_err(|error| error.to_string())?;
    store.save(&library).map_err(|error| error.to_string())?;
    Ok(profile_state(&library))
}

#[tauri::command(async)]
fn set_profile_mod_enabled(
    app: tauri::AppHandle,
    profile_id: String,
    mod_id: String,
    enabled: bool,
) -> Result<ProfileState, String> {
    let profile_id = profile_id
        .parse::<ProfileId>()
        .map_err(|error| error.to_string())?;
    let mod_id = ModId::new(mod_id).map_err(|error| error.to_string())?;
    let library_write = app.state::<LibraryWrite>();
    let _write_guard = library_write.lock().map_err(|error| error.to_string())?;
    let store = app_library_store(&app)?;
    let mut library = store.load().map_err(|error| error.to_string())?;
    library
        .set_mod_enabled(profile_id, &mod_id, enabled)
        .map_err(|error| error.to_string())?;
    store.save(&library).map_err(|error| error.to_string())?;
    Ok(profile_state(&library))
}

#[tauri::command(async)]
fn set_profile_mod_option_enabled(
    app: tauri::AppHandle,
    profile_id: String,
    mod_id: String,
    option_id: String,
    enabled: bool,
) -> Result<ProfileState, String> {
    let profile_id = profile_id
        .parse::<ProfileId>()
        .map_err(|error| error.to_string())?;
    let mod_id = ModId::new(mod_id).map_err(|error| error.to_string())?;
    let library_write = app.state::<LibraryWrite>();
    let _write_guard = library_write.lock().map_err(|error| error.to_string())?;
    let store = app_library_store(&app)?;
    let mut library = store.load().map_err(|error| error.to_string())?;
    library
        .set_mod_option_enabled(profile_id, &mod_id, &option_id, enabled)
        .map_err(|error| error.to_string())?;
    store.save(&library).map_err(|error| error.to_string())?;
    Ok(profile_state(&library))
}

#[tauri::command(async)]
fn move_profile_mod(
    app: tauri::AppHandle,
    profile_id: String,
    mod_id: String,
    direction: String,
) -> Result<ProfileState, String> {
    let profile_id = profile_id
        .parse::<ProfileId>()
        .map_err(|error| error.to_string())?;
    let mod_id = ModId::new(mod_id).map_err(|error| error.to_string())?;
    let direction = match direction.as_str() {
        "earlier" => MoveDirection::Earlier,
        "later" => MoveDirection::Later,
        "first" => MoveDirection::First,
        "last" => MoveDirection::Last,
        _ => return Err("Dirección de prioridad desconocida".to_owned()),
    };
    let library_write = app.state::<LibraryWrite>();
    let _write_guard = library_write.lock().map_err(|error| error.to_string())?;
    let store = app_library_store(&app)?;
    let mut library = store.load().map_err(|error| error.to_string())?;
    library
        .move_mod(profile_id, &mod_id, direction)
        .map_err(|error| error.to_string())?;
    store.save(&library).map_err(|error| error.to_string())?;
    Ok(profile_state(&library))
}

#[tauri::command(async)]
fn resolve_profile(app: tauri::AppHandle, profile_id: String) -> Result<ResolutionReport, String> {
    let profile_id = profile_id
        .parse::<ProfileId>()
        .map_err(|error| error.to_string())?;
    let library = app_library_store(&app)?
        .load()
        .map_err(|error| error.to_string())?;
    require_game_profile(&library, profile_id)?;
    ProfileResolver::resolve(&library, profile_id).map_err(|error| error.to_string())
}

#[tauri::command]
async fn preview_profile_plan(
    app: tauri::AppHandle,
    profile_id: String,
) -> Result<PatchPlanPreview, String> {
    // Hashing every enabled package can take minutes with large mods.
    tauri::async_runtime::spawn_blocking(move || build_plan_preview(&app, &profile_id))
        .await
        .map_err(|error| error.to_string())?
}

fn build_plan_preview(
    app: &tauri::AppHandle,
    profile_id: &str,
) -> Result<PatchPlanPreview, String> {
    let profile_id = profile_id
        .parse::<ProfileId>()
        .map_err(|error| error.to_string())?;
    let library = app_library_store(app)?
        .load()
        .map_err(|error| error.to_string())?;
    require_game_profile(&library, profile_id)?;
    let prepared = prepare_profile_plan(
        &library,
        profile_id,
        InstallationId::new(),
        &PackageLimits::default(),
    )
    .map_err(|error| error.to_string())?;
    let outcome = prepared
        .outcome
        .ok_or_else(|| "El perfil contiene problemas que bloquean el plan".to_owned())?;
    let operation_count = outcome.plan.operations().len();
    let conflict_count = outcome.conflicts.len();
    let operations = outcome
        .plan
        .operations()
        .iter()
        .enumerate()
        .map(|(index, operation)| {
            let (action, content_path, size) = match &operation.action {
                PatchAction::Replace(content) => (
                    "replace",
                    Some(content.path.as_str().to_owned()),
                    Some(content.size),
                ),
                PatchAction::CopyOriginal(source) => (
                    "copy_original",
                    Some(plan_target_preview(source).value),
                    None,
                ),
                PatchAction::Add(content) => (
                    "add",
                    Some(content.path.as_str().to_owned()),
                    Some(content.size),
                ),
                PatchAction::Remove => ("remove", None, None),
                PatchAction::ListPatch { patches, .. } => (
                    "list_patch",
                    None,
                    patches
                        .iter()
                        .try_fold(0_u64, |total, patch| total.checked_add(patch.size)),
                ),
                PatchAction::Transform(recipe) => {
                    ("transform", None, recipe.required_staging_bytes().ok())
                }
            };
            PatchOperationPreview {
                order: index + 1,
                source_mod: operation.source_mod.to_string(),
                action: action.to_owned(),
                target: plan_target_preview(&operation.target),
                content_path,
                size,
            }
        })
        .collect();
    let conflicts = outcome
        .conflicts
        .iter()
        .map(|conflict| PatchConflictPreview {
            target: plan_target_preview(&conflict.target),
            mods: conflict.mods.iter().map(ToString::to_string).collect(),
        })
        .collect();
    app.state::<plan_preview::PreviewCache>()
        .insert(PatchPlanPreview {
            preview_id: outcome.plan.id().to_string(),
            page_size: plan_preview::PAGE_SIZE,
            operation_offset: 0,
            conflict_offset: 0,
            operation_count,
            required_staging_bytes: outcome.plan.required_staging_bytes(),
            verified_packages: prepared.verified_packages,
            conflict_count,
            installation_bound: false,
            operations,
            conflicts,
        })
}

#[tauri::command]
fn preview_plan_page(
    cache: tauri::State<'_, plan_preview::PreviewCache>,
    preview_id: String,
    operation_page: usize,
    conflict_page: usize,
) -> Result<PatchPlanPreview, String> {
    cache.page(&preview_id, operation_page, conflict_page)
}

fn plan_target_preview(target: &AssetTarget) -> PlanTargetPreview {
    match target {
        AssetTarget::Path(path) => PlanTargetPreview {
            kind: "path".to_owned(),
            value: path.as_str().to_owned(),
        },
        AssetTarget::PartitionedPath { partition, path } => PlanTargetPreview {
            kind: "path".to_owned(),
            value: format!("{path} (package: {partition})"),
        },
        AssetTarget::Opaque { namespace, key } => PlanTargetPreview {
            kind: "opaque".to_owned(),
            value: format!("{namespace}:{key}"),
        },
    }
}

fn open_local_package(path: String) -> Result<(PathBuf, ModPackage), String> {
    if path.is_empty() || path.len() > 4096 {
        return Err("La ruta del paquete no es válida".to_owned());
    }
    let path = PathBuf::from(path);
    if !path.is_absolute() || !path.is_file() {
        return Err("El paquete debe ser un archivo local existente".to_owned());
    }
    let path = path.canonicalize().map_err(|error| error.to_string())?;
    let package =
        ModPackage::open(&path, &PackageLimits::default()).map_err(|error| error.to_string())?;
    Ok((path, package))
}

fn app_library_store(app: &tauri::AppHandle) -> Result<LibraryStore, String> {
    let data_dir = app
        .path()
        .app_data_dir()
        .map_err(|error| error.to_string())?;
    LibraryStore::new(data_dir.join("library.json")).map_err(|error| error.to_string())
}

fn package_key(mod_id: String, version: String) -> Result<PackageKey, String> {
    Ok(PackageKey {
        mod_id: ModId::new(mod_id).map_err(|error| error.to_string())?,
        version: Version::parse(&version).map_err(|error| error.to_string())?,
    })
}

fn require_game_profile(library: &ModLibrary, profile_id: ProfileId) -> Result<(), String> {
    let profile = library
        .profiles
        .iter()
        .find(|profile| profile.id == profile_id)
        .ok_or_else(|| "El perfil no existe".to_owned())?;
    if profile.game.is_none() {
        return Err(
            "Este perfil antiguo es de colección. Crea un perfil para un juego concreto."
                .to_owned(),
        );
    }
    Ok(())
}

fn profile_state(library: &ModLibrary) -> ProfileState {
    ProfileState {
        active_profile: library.active_profile.map(|id| id.to_string()),
        profiles: library
            .profiles
            .iter()
            .map(|profile| ProfileSummary {
                id: profile.id.to_string(),
                name: profile.name.clone(),
                product_id: if profile.edition.as_str() == "khmelonmix-ds" {
                    "khmelonmix".to_owned()
                } else {
                    KH_PRODUCTS
                        .iter()
                        .find(|product| product.edition == profile.edition.as_str())
                        .map_or_else(|| "custom".to_owned(), |product| product.id.to_owned())
                },
                edition: profile.edition.to_string(),
                game_id: profile.game.as_ref().map(ToString::to_string),
                mods: profile
                    .mods
                    .iter()
                    .map(|selection| {
                        let record = library
                            .packages
                            .iter()
                            .find(|package| package.key == selection.package);
                        let name = record.map_or_else(
                            || selection.package.mod_id.to_string(),
                            |package| package.name.clone(),
                        );
                        let options = record
                            .and_then(|package| {
                                package
                                    .variants
                                    .iter()
                                    .find(|variant| variant.id == selection.variant_id)
                            })
                            .into_iter()
                            .flat_map(|variant| &variant.options)
                            .map(|option| ProfileModOptionSummary {
                                id: option.id.clone(),
                                name: option.name.clone(),
                                operation_count: option.operation_count,
                                enabled: selection.enabled_options.contains(&option.id),
                            })
                            .collect();
                        ProfileModSummary {
                            id: selection.package.mod_id.to_string(),
                            version: selection.package.version.to_string(),
                            name,
                            variant_id: selection.variant_id.clone(),
                            enabled: selection.enabled,
                            priority: selection.priority,
                            options,
                        }
                    })
                    .collect(),
            })
            .collect(),
    }
}

fn mod_summary_from_manifest(
    path: &Path,
    manifest: &moogle_mod_package::ModManifest,
) -> ModSummary {
    ModSummary {
        auto_profile_id: None,
        id: manifest.id.to_string(),
        version: manifest.version.to_string(),
        name: manifest.name.clone(),
        authors: manifest.authors.clone(),
        path: display_path(path),
        variants: manifest
            .variants
            .iter()
            .map(|variant| ModVariantSummary {
                id: variant.id.to_string(),
                games: variant.games.iter().map(ToString::to_string).collect(),
                editions: variant.editions.iter().map(ToString::to_string).collect(),
                operation_count: variant.operations.len()
                    + variant
                        .optional_groups
                        .iter()
                        .map(|group| group.operations.len())
                        .sum::<usize>(),
                options: variant
                    .optional_groups
                    .iter()
                    .map(|group| ModOptionSummary {
                        id: group.id.clone(),
                        name: group.name.clone(),
                        operation_count: group.operations.len(),
                    })
                    .collect(),
            })
            .collect(),
    }
}

fn mod_summary_from_record(record: &PackageRecord) -> ModSummary {
    ModSummary {
        auto_profile_id: None,
        id: record.key.mod_id.to_string(),
        version: record.key.version.to_string(),
        name: record.name.clone(),
        authors: record.authors.clone(),
        path: display_path(&record.path),
        variants: record
            .variants
            .iter()
            .map(|variant| ModVariantSummary {
                id: variant.id.clone(),
                games: variant.games.iter().map(ToString::to_string).collect(),
                editions: variant.editions.iter().map(ToString::to_string).collect(),
                operation_count: variant.operation_count,
                options: variant
                    .options
                    .iter()
                    .map(|option| ModOptionSummary {
                        id: option.id.clone(),
                        name: option.name.clone(),
                        operation_count: option.operation_count,
                    })
                    .collect(),
            })
            .collect(),
    }
}

fn build_discovery_response(
    steam: &SteamDiscoveryReport,
    epic: &EpicDiscoveryReport,
) -> DiscoveryResponse {
    let products = KH_PRODUCTS
        .iter()
        .map(|product| {
            let mut installations = Vec::new();
            if let Some(installation) = steam
                .installations
                .iter()
                .find(|installation| installation.product.id == product.id)
            {
                installations.push(InstallationCandidate {
                    store: "Steam".to_owned(),
                    version: format!("Build {}", installation.build_id),
                    root: display_path(&installation.root),
                    validation: validation_for(product.id, &installation.root),
                });
            }
            if let Some(installation) = epic
                .installations
                .iter()
                .find(|installation| installation.product.id == product.id)
            {
                installations.push(InstallationCandidate {
                    store: "Epic".to_owned(),
                    version: installation.app_version.clone(),
                    root: display_path(&installation.root),
                    validation: validation_for(product.id, &installation.root),
                });
            }
            ProductSlot {
                id: product.id.to_owned(),
                display_name: product.display_name.to_owned(),
                games: product.games.iter().map(ToString::to_string).collect(),
                installations,
            }
        })
        .collect::<Vec<_>>();
    let detected_count = products
        .iter()
        .filter(|product| !product.installations.is_empty())
        .count();
    let warnings = steam
        .warnings
        .iter()
        .map(|warning| {
            format!(
                "Steam · {} · {}",
                display_path(&warning.path),
                warning.message
            )
        })
        .chain(epic.warnings.iter().map(|warning| {
            format!(
                "Epic · {} · {}",
                display_path(&warning.path),
                warning.message
            )
        }))
        .collect();
    DiscoveryResponse {
        detected_count,
        products,
        warnings,
    }
}

fn validation_for(product_id: &str, root: &Path) -> ValidationDto {
    match validate_product_root(product_id, root) {
        Ok(report) => validation_dto(&report),
        Err(error) => ValidationDto {
            state: "metadata-only".to_owned(),
            marker: None,
            issues: vec![error.to_string()],
        },
    }
}

fn validation_dto(report: &ValidationReport) -> ValidationDto {
    if let Some(marker) = report.matched() {
        return ValidationDto {
            state: "validated".to_owned(),
            marker: Some(display_path(&marker.path)),
            issues: Vec::new(),
        };
    }
    let issues = report
        .candidates
        .iter()
        .map(|candidate| match &candidate.state {
            CandidateState::Missing => {
                format!("No existe {}", candidate.relative_path.as_path().display())
            }
            CandidateState::Rejected(reason) => {
                format!("{}: {reason}", candidate.relative_path.as_path().display())
            }
            CandidateState::Matched(_) => unreachable!("matched marker returned above"),
        })
        .collect();
    ValidationDto {
        state: "not-validated".to_owned(),
        marker: None,
        issues,
    }
}

fn current_host() -> HostPlatform {
    if cfg!(target_os = "windows") {
        HostPlatform::Windows
    } else if cfg!(target_os = "linux") {
        HostPlatform::Linux
    } else if cfg!(target_os = "macos") {
        HostPlatform::MacOs
    } else {
        HostPlatform::Other(std::env::consts::OS.to_owned())
    }
}

fn display_path(path: &Path) -> String {
    let display = path.to_string_lossy();
    if cfg!(target_os = "windows") {
        let windows = display.replace('/', "\\");
        windows
            .strip_prefix(r"\\?\UNC\")
            .map(|path| format!(r"\\{path}"))
            .or_else(|| windows.strip_prefix(r"\\?\").map(ToOwned::to_owned))
            .unwrap_or(windows)
    } else {
        display.into_owned()
    }
}

/// Starts the desktop manager.
pub fn run() {
    tauri::Builder::default()
        .manage(import_jobs::Pending::default())
        .manage(import_jobs::Jobs::default())
        .manage(LibraryWrite::default())
        .manage(mod_catalog::Listing::default())
        .manage(plan_preview::PreviewCache::default())
        .manage(profile_install::Jobs::default())
        .manage(khmelonmix::Jobs::default())
        .setup(|app| {
            // Not needed for the first screen, so it must not delay the window.
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                let _ = import_jobs::cleanup_stale_staging(&handle);
            });
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event
                && (window.state::<profile_install::Jobs>().busy()
                    || window.state::<khmelonmix::Jobs>().busy())
            {
                api.prevent_close();
            }
        })
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            discover_installations,
            validate_manual_installation,
            launch_game,
            profile_install::profile_install_status,
            profile_install::profile_install_progress,
            profile_install::cancel_profile_install,
            profile_install::run_profile_install,
            profile_install::play::run_profile_launch,
            approved_code::approved_mods,
            approved_code::forget_approved_code,
            khmelonmix::khmelonmix_status,
            khmelonmix::khmelonmix_update_status,
            khmelonmix::open_khmelonmix_assets_download,
            khmelonmix::set_khmelonmix_rom_directory,
            khmelonmix::khmelonmix_progress,
            khmelonmix::cancel_khmelonmix_operation,
            khmelonmix::install_khmelonmix,
            khmelonmix::install_khmelonmix_assets,
            khmelonmix::remove_khmelonmix,
            khmelonmix::launch_khmelonmix,
            inspect_mod_package,
            load_mod_library,
            mod_presentation::get_mod_presentation,
            mod_presentation::open_mod_repository,
            mod_presentation::get_mod_files,
            theme_art::get_theme_art,
            mod_catalog::mod_catalog,
            mod_catalog::mod_catalog_details,
            mod_catalog::open_catalog_mod,
            import_mod_package,
            import_jobs::cancel_mod_operation,
            import_jobs::validate_repository_lua,
            download_external_source,
            inspect_repository_source,
            inspect_legacy_archive_source,
            inspect_legacy_archive_url_source,
            inspect_local_pak_source,
            import_local_pak_source,
            import_reviewed_repository,
            remove_mod_package,
            load_profile_state,
            create_profile,
            rename_profile,
            delete_profile,
            activate_profile,
            assign_profile_mod,
            unassign_profile_mod,
            set_profile_mod_enabled,
            set_profile_mod_option_enabled,
            move_profile_mod,
            resolve_profile,
            preview_profile_plan,
            preview_plan_page
        ])
        .run(tauri::generate_context!())
        .expect("failed to run Moogle Workshop desktop");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_store_reports_still_return_exactly_three_slots() {
        let response = build_discovery_response(
            &SteamDiscoveryReport::default(),
            &EpicDiscoveryReport::default(),
        );
        assert_eq!(response.products.len(), 3);
        assert_eq!(response.detected_count, 0);
        assert!(
            response
                .products
                .iter()
                .all(|product| product.installations.is_empty())
        );
    }

    #[test]
    fn mod_inspection_rejects_non_absolute_paths_before_opening() {
        assert!(inspect_mod_package("relative.khmod".to_owned()).is_err());
    }

    #[test]
    fn source_dispatch_distinguishes_git_from_direct_packages() {
        assert!(is_git_repository_url("https://codeberg.org/team/mod.git"));
        assert!(is_git_repository_url("https://github.com/team/mod"));
        assert!(!is_git_repository_url("https://mods.example/mod.khmod"));
        assert!(!is_git_repository_url(
            "https://mods.example/mod.PAK?download=1"
        ));
    }

    #[test]
    fn collection_ids_cannot_be_launched_as_games() {
        assert!(validate_game_executable("kh-1.5-2.5", "kh-1.5-2.5", Path::new("unused")).is_err());
    }

    #[test]
    fn profile_state_maps_a_catalog_edition_back_to_its_product() {
        let mut library = ModLibrary::default();
        let profile_id = library
            .create_profile(
                "Perfil de prueba",
                EditionId::new("pc-hd-2.8").expect("valid catalog edition"),
            )
            .expect("valid profile");

        let state = profile_state(&library);
        assert_eq!(state.active_profile, Some(profile_id.to_string()));
        assert_eq!(state.profiles.len(), 1);
        assert_eq!(state.profiles[0].product_id, "kh-2.8");
    }

    #[test]
    fn profile_state_preserves_the_khmelonmix_product_scope() {
        let mut library = ModLibrary::default();
        let profile_id = library
            .create_game_profile(
                "Nintendo DS profile",
                EditionId::new("khmelonmix-ds").expect("valid KHMelonMix edition"),
                GameId::new("kh-358-2-days").expect("valid Nintendo DS game id"),
            )
            .expect("valid profile");

        let state = profile_state(&library);
        assert_eq!(state.active_profile, Some(profile_id.to_string()));
        assert_eq!(state.profiles.len(), 1);
        assert_eq!(state.profiles[0].product_id, "khmelonmix");
        assert_eq!(state.profiles[0].game_id.as_deref(), Some("kh-358-2-days"));
    }
}
