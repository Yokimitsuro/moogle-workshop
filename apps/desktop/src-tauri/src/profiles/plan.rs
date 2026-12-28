use moogle_domain::{AssetTarget, InstallationId, PatchAction, ProfileId};
use moogle_mod_package::PackageLimits;
use moogle_profile_planner::prepare_profile_plan;
use serde::Serialize;
use tauri::Manager;

use crate::library::store::app_library_store;
use crate::profiles::state::require_game_profile;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PatchPlanPreview {
    pub(super) preview_id: String,
    pub(super) page_size: usize,
    pub(super) operation_offset: usize,
    pub(super) conflict_offset: usize,
    pub(super) operation_count: usize,
    pub(super) required_staging_bytes: u64,
    pub(super) verified_packages: usize,
    pub(super) conflict_count: usize,
    pub(super) installation_bound: bool,
    pub(super) operations: Vec<PatchOperationPreview>,
    pub(super) conflicts: Vec<PatchConflictPreview>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct PatchOperationPreview {
    pub(super) order: usize,
    pub(super) source_mod: String,
    pub(super) action: String,
    pub(super) target: PlanTargetPreview,
    pub(super) content_path: Option<String>,
    pub(super) size: Option<u64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct PatchConflictPreview {
    pub(super) target: PlanTargetPreview,
    pub(super) mods: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PlanTargetPreview {
    pub(super) kind: String,
    pub(crate) value: String,
}

#[tauri::command]
pub(crate) async fn preview_profile_plan(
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
    app.state::<crate::profiles::preview_cache::PreviewCache>()
        .insert(PatchPlanPreview {
            preview_id: outcome.plan.id().to_string(),
            page_size: crate::profiles::preview_cache::PAGE_SIZE,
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
pub(crate) fn preview_plan_page(
    cache: tauri::State<'_, crate::profiles::preview_cache::PreviewCache>,
    preview_id: String,
    operation_page: usize,
    conflict_page: usize,
) -> Result<PatchPlanPreview, String> {
    cache.page(&preview_id, operation_page, conflict_page)
}

pub(crate) fn plan_target_preview(target: &AssetTarget) -> PlanTargetPreview {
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
