use moogle_domain::{
    AssetTarget, EditionId, HostPlatform, InstallationId, ModId, PatchAction, ProfileId,
};
use moogle_installation_pc::{CandidateState, ValidationReport, validate_product_root};
use moogle_library::{ModLibrary, MoveDirection, PackageKey, PackageRecord};
use moogle_library_store::LibraryStore;
use moogle_mod_package::{ModPackage, PackageLimits};
use moogle_product_catalog::{KH_PRODUCTS, product_by_id};
use moogle_profile_planner::{package_record, prepare_profile_plan};
use moogle_profile_resolver::{ProfileResolver, ResolutionReport};
use moogle_repository_import::import_repository;
use moogle_source_download::{SourceKind, download_to_quarantine};
use moogle_store_epic::{DiscoveryLimits as EpicLimits, EpicDiscoveryReport, discover_epic_auto};
use moogle_store_steam::{
    DiscoveryLimits as SteamLimits, SteamDiscoveryReport, discover_steam_auto,
};
use semver::Version;
use serde::Serialize;
use std::path::{Path, PathBuf};
use tauri::Manager;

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
struct ModSummary {
    id: String,
    version: String,
    name: String,
    authors: Vec<String>,
    path: String,
    variants: Vec<ModVariantSummary>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ModVariantSummary {
    id: String,
    games: Vec<String>,
    editions: Vec<String>,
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
}

const MAX_PLAN_PREVIEW_ITEMS: usize = 200;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct PatchPlanPreview {
    operation_count: usize,
    required_staging_bytes: u64,
    verified_packages: usize,
    conflict_count: usize,
    installation_bound: bool,
    operations_truncated: bool,
    conflicts_truncated: bool,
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

#[tauri::command]
fn discover_installations() -> DiscoveryResponse {
    let host = current_host();
    let steam = discover_steam_auto(host.clone(), &[], &SteamLimits::default());
    let epic = discover_epic_auto(host, &[], &EpicLimits::default());
    build_discovery_response(&steam, &epic)
}

#[tauri::command]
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

#[tauri::command]
fn inspect_mod_package(path: String) -> Result<ModSummary, String> {
    let (path, package) = open_local_package(path)?;
    Ok(mod_summary_from_manifest(&path, package.manifest()))
}

#[tauri::command]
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
fn import_mod_package(app: tauri::AppHandle, path: String) -> Result<ModSummary, String> {
    let (_, package) = open_local_package(path)?;
    package.verify_all().map_err(|error| error.to_string())?;
    let record = package_record(&package);
    let summary = mod_summary_from_record(&record);
    let store = app_library_store(&app)?;
    let mut library = store.load().map_err(|error| error.to_string())?;
    library
        .import_package(record)
        .map_err(|error| error.to_string())?;
    store.save(&library).map_err(|error| error.to_string())?;
    Ok(summary)
}

#[tauri::command]
async fn download_external_source(
    app: tauri::AppHandle,
    url: String,
    risk_accepted: bool,
) -> Result<ExternalDownloadResponse, String> {
    if !risk_accepted {
        return Err("Debes aceptar el aviso de contenido externo".to_owned());
    }
    let data_dir = app
        .path()
        .app_data_dir()
        .map_err(|error| error.to_string())?;
    tauri::async_runtime::spawn_blocking(move || {
        if is_git_repository_url(&url) {
            let imported = import_repository(
                &url,
                &data_dir.join("repository-staging"),
                &data_dir.join("packages"),
            )
            .map_err(|error| error.to_string())?;
            let (_, package) = open_local_package(display_path(&imported.package_path))?;
            package.verify_all().map_err(|error| error.to_string())?;
            let record = package_record(&package);
            let summary = mod_summary_from_record(&record);
            let store = LibraryStore::new(data_dir.join("library.json"))
                .map_err(|error| error.to_string())?;
            let mut library = store.load().map_err(|error| error.to_string())?;
            library
                .import_package(record)
                .map_err(|error| error.to_string())?;
            store.save(&library).map_err(|error| error.to_string())?;
            return Ok(ExternalDownloadResponse {
                kind: "git-repository".to_owned(),
                state: "imported".to_owned(),
                path: display_path(&imported.package_path),
                sha256: imported.package_sha256,
                size: imported.package_size,
                reused: imported.reused,
                verified: true,
                imported_mod: Some(summary),
            });
        }
        let downloaded = download_to_quarantine(&url, &data_dir.join("quarantine"))
            .map_err(|error| error.to_string())?;
        let mut imported_mod = None;
        let verified = downloaded.kind == SourceKind::Khmod;
        if verified {
            let (_, package) = open_local_package(display_path(&downloaded.path))?;
            package.verify_all().map_err(|error| error.to_string())?;
            let record = package_record(&package);
            let summary = mod_summary_from_record(&record);
            let store = LibraryStore::new(data_dir.join("library.json"))
                .map_err(|error| error.to_string())?;
            let mut library = store.load().map_err(|error| error.to_string())?;
            library
                .import_package(record)
                .map_err(|error| error.to_string())?;
            store.save(&library).map_err(|error| error.to_string())?;
            imported_mod = Some(summary);
        }
        Ok(ExternalDownloadResponse {
            kind: downloaded.kind.as_str().to_owned(),
            state: if verified { "imported" } else { "quarantined" }.to_owned(),
            path: display_path(&downloaded.path),
            sha256: downloaded.sha256,
            size: downloaded.size,
            reused: downloaded.reused,
            verified,
            imported_mod,
        })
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

#[tauri::command]
fn remove_mod_package(
    app: tauri::AppHandle,
    mod_id: String,
    version: String,
) -> Result<Vec<ModSummary>, String> {
    let key = PackageKey {
        mod_id: ModId::new(mod_id).map_err(|error| error.to_string())?,
        version: Version::parse(&version).map_err(|error| error.to_string())?,
    };
    let store = app_library_store(&app)?;
    let mut library = store.load().map_err(|error| error.to_string())?;
    library
        .remove_package(&key)
        .map_err(|error| error.to_string())?;
    store.save(&library).map_err(|error| error.to_string())?;
    Ok(library
        .packages
        .iter()
        .map(mod_summary_from_record)
        .collect())
}

#[tauri::command]
fn load_profile_state(app: tauri::AppHandle) -> Result<ProfileState, String> {
    let library = app_library_store(&app)?
        .load()
        .map_err(|error| error.to_string())?;
    Ok(profile_state(&library))
}

#[tauri::command]
fn create_profile(app: tauri::AppHandle, product_id: String) -> Result<ProfileState, String> {
    let product = product_by_id(&product_id).ok_or_else(|| "Producto desconocido".to_owned())?;
    let edition = EditionId::new(product.edition).map_err(|error| error.to_string())?;
    let store = app_library_store(&app)?;
    let mut library = store.load().map_err(|error| error.to_string())?;
    library
        .create_profile(profile_name(product.id), edition)
        .map_err(|error| error.to_string())?;
    store.save(&library).map_err(|error| error.to_string())?;
    Ok(profile_state(&library))
}

#[tauri::command]
fn activate_profile(app: tauri::AppHandle, profile_id: String) -> Result<ProfileState, String> {
    let profile_id = profile_id
        .parse::<ProfileId>()
        .map_err(|error| error.to_string())?;
    let store = app_library_store(&app)?;
    let mut library = store.load().map_err(|error| error.to_string())?;
    library
        .set_active_profile(profile_id)
        .map_err(|error| error.to_string())?;
    store.save(&library).map_err(|error| error.to_string())?;
    Ok(profile_state(&library))
}

#[tauri::command]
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
    let store = app_library_store(&app)?;
    let mut library = store.load().map_err(|error| error.to_string())?;
    let priority = library
        .profiles
        .iter()
        .find(|profile| profile.id == profile_id)
        .ok_or_else(|| format!("El perfil {profile_id} no existe"))?
        .mods
        .iter()
        .map(|selection| selection.priority)
        .max()
        .unwrap_or(-1)
        .saturating_add(1);
    library
        .assign_mod(profile_id, key, variant_id, priority)
        .map_err(|error| error.to_string())?;
    store.save(&library).map_err(|error| error.to_string())?;
    Ok(profile_state(&library))
}

#[tauri::command]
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
    let store = app_library_store(&app)?;
    let mut library = store.load().map_err(|error| error.to_string())?;
    library
        .set_mod_enabled(profile_id, &mod_id, enabled)
        .map_err(|error| error.to_string())?;
    store.save(&library).map_err(|error| error.to_string())?;
    Ok(profile_state(&library))
}

#[tauri::command]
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
        _ => return Err("Dirección de prioridad desconocida".to_owned()),
    };
    let store = app_library_store(&app)?;
    let mut library = store.load().map_err(|error| error.to_string())?;
    library
        .move_mod(profile_id, &mod_id, direction)
        .map_err(|error| error.to_string())?;
    store.save(&library).map_err(|error| error.to_string())?;
    Ok(profile_state(&library))
}

#[tauri::command]
fn resolve_profile(app: tauri::AppHandle, profile_id: String) -> Result<ResolutionReport, String> {
    let profile_id = profile_id
        .parse::<ProfileId>()
        .map_err(|error| error.to_string())?;
    let library = app_library_store(&app)?
        .load()
        .map_err(|error| error.to_string())?;
    ProfileResolver::resolve(&library, profile_id).map_err(|error| error.to_string())
}

#[tauri::command]
fn preview_profile_plan(
    app: tauri::AppHandle,
    profile_id: String,
) -> Result<PatchPlanPreview, String> {
    let profile_id = profile_id
        .parse::<ProfileId>()
        .map_err(|error| error.to_string())?;
    let library = app_library_store(&app)?
        .load()
        .map_err(|error| error.to_string())?;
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
        .take(MAX_PLAN_PREVIEW_ITEMS)
        .enumerate()
        .map(|(index, operation)| {
            let (action, content_path, size) = match &operation.action {
                PatchAction::Replace(content) => (
                    "replace",
                    Some(content.path.as_str().to_owned()),
                    Some(content.size),
                ),
                PatchAction::Add(content) => (
                    "add",
                    Some(content.path.as_str().to_owned()),
                    Some(content.size),
                ),
                PatchAction::Remove => ("remove", None, None),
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
        .take(MAX_PLAN_PREVIEW_ITEMS)
        .map(|conflict| PatchConflictPreview {
            target: plan_target_preview(&conflict.target),
            mods: conflict.mods.iter().map(ToString::to_string).collect(),
        })
        .collect();
    Ok(PatchPlanPreview {
        operation_count,
        required_staging_bytes: outcome.plan.required_staging_bytes(),
        verified_packages: prepared.verified_packages,
        conflict_count,
        installation_bound: false,
        operations_truncated: operation_count > MAX_PLAN_PREVIEW_ITEMS,
        conflicts_truncated: conflict_count > MAX_PLAN_PREVIEW_ITEMS,
        operations,
        conflicts,
    })
}

fn plan_target_preview(target: &AssetTarget) -> PlanTargetPreview {
    match target {
        AssetTarget::Path(path) => PlanTargetPreview {
            kind: "path".to_owned(),
            value: path.as_str().to_owned(),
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

fn profile_name(product_id: &str) -> &'static str {
    match product_id {
        "kh-1.5-2.5" => "Perfil KH 1.5+2.5",
        "kh-2.8" => "Perfil KH 2.8",
        "kh3" => "Perfil KH3",
        _ => "Perfil Kingdom Hearts",
    }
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
                product_id: KH_PRODUCTS
                    .iter()
                    .find(|product| product.edition == profile.edition.as_str())
                    .map_or_else(|| "custom".to_owned(), |product| product.id.to_owned()),
                edition: profile.edition.to_string(),
                mods: profile
                    .mods
                    .iter()
                    .map(|selection| {
                        let name = library
                            .packages
                            .iter()
                            .find(|package| package.key == selection.package)
                            .map_or_else(
                                || selection.package.mod_id.to_string(),
                                |package| package.name.clone(),
                            );
                        ProfileModSummary {
                            id: selection.package.mod_id.to_string(),
                            version: selection.package.version.to_string(),
                            name,
                            variant_id: selection.variant_id.clone(),
                            enabled: selection.enabled,
                            priority: selection.priority,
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
                operation_count: variant.operations.len(),
            })
            .collect(),
    }
}

fn mod_summary_from_record(record: &PackageRecord) -> ModSummary {
    ModSummary {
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

/// Starts the read-only desktop shell.
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            discover_installations,
            validate_manual_installation,
            inspect_mod_package,
            load_mod_library,
            import_mod_package,
            download_external_source,
            remove_mod_package,
            load_profile_state,
            create_profile,
            activate_profile,
            assign_profile_mod,
            set_profile_mod_enabled,
            move_profile_mod,
            resolve_profile,
            preview_profile_plan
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
}
