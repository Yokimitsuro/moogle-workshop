use moogle_repository_import::RepositoryReview;
use serde::{Deserialize, Serialize};

use crate::library::LibraryState;
use crate::library::summary::ModSummary;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ExternalDownloadResponse {
    pub(super) kind: String,
    pub(super) state: String,
    pub(super) path: String,
    pub(super) sha256: String,
    pub(super) size: u64,
    pub(super) reused: bool,
    pub(super) verified: bool,
    pub(super) imported_mod: Option<ModSummary>,
    pub(super) imported_dependencies: Vec<ModSummary>,
}

#[tauri::command]
pub(crate) async fn import_mod_package(
    app: tauri::AppHandle,
    path: String,
    operation_id: String,
) -> Result<ModSummary, String> {
    tauri::async_runtime::spawn_blocking(move || {
        crate::imports::import_local(app, operation_id, path)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub(crate) async fn inspect_repository_source(
    app: tauri::AppHandle,
    url: String,
    risk_accepted: bool,
    operation_id: String,
) -> Result<RepositoryReview, String> {
    if !risk_accepted {
        return Err("Debes aceptar el aviso antes de descargar el repositorio".into());
    }
    tauri::async_runtime::spawn_blocking(move || crate::imports::inspect(app, operation_id, url))
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
pub(crate) async fn inspect_legacy_archive_source(
    app: tauri::AppHandle,
    path: String,
    operation_id: String,
) -> Result<RepositoryReview, String> {
    tauri::async_runtime::spawn_blocking(move || {
        crate::imports::inspect_archive(app, operation_id, path)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub(crate) async fn inspect_legacy_archive_url_source(
    app: tauri::AppHandle,
    url: String,
    risk_accepted: bool,
    operation_id: String,
) -> Result<RepositoryReview, String> {
    if !risk_accepted {
        return Err("Accept the external content warning before downloading the archive.".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        crate::imports::inspect_archive_url(app, operation_id, url)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub(crate) async fn inspect_local_pak_source(
    app: tauri::AppHandle,
    path: String,
    operation_id: String,
) -> Result<crate::imports::unreal_pak::PakSourceReview, String> {
    tauri::async_runtime::spawn_blocking(move || {
        crate::imports::inspect_pak(app, operation_id, path)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub(crate) async fn import_local_pak_source(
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
        crate::imports::import_pak(app, operation_id, path, expected_sha256, selected_game)
    })
    .await
    .map_err(|error| error.to_string())?
}

/// What the player chose after reading what the mod is.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ImportAnswers {
    /// The game to import, when the mod does not say it or has several.
    pub(super) game: Option<String>,
    /// The games that get the mod, when it works in several.
    pub(super) places: Vec<String>,
    /// The identifiers of the optional parts.
    pub(super) options: Vec<String>,
    /// Another game of the same collection comes after this one.
    pub(super) more: bool,
    /// The name of the profile of a seed.
    pub(super) profile: Option<String>,
}

#[tauri::command]
pub(crate) async fn import_reviewed_repository(
    app: tauri::AppHandle,
    token: String,
    answers: ImportAnswers,
    risk_accepted: bool,
    operation_id: String,
) -> Result<ExternalDownloadResponse, String> {
    if !risk_accepted {
        return Err("Debes aceptar el aviso antes de importar".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        crate::imports::import(app, operation_id, token, &answers)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub(crate) async fn update_mod(
    app: tauri::AppHandle,
    mod_id: String,
    version: String,
    operation_id: String,
) -> Result<LibraryState, String> {
    tauri::async_runtime::spawn_blocking(move || {
        crate::imports::update(app, operation_id, mod_id, version)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub(crate) async fn download_external_source(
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
        crate::imports::download(app, operation_id, url, selected_game)
    })
    .await
    .map_err(|error| error.to_string())?
}

pub(crate) fn is_git_repository_url(url: &str) -> bool {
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
        ".days",
        ".recoded",
    ]
    .iter()
    .any(|extension| path.ends_with(extension))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_dispatch_distinguishes_git_from_direct_packages() {
        assert!(is_git_repository_url("https://codeberg.org/team/mod.git"));
        assert!(is_git_repository_url("https://github.com/team/mod"));
        assert!(!is_git_repository_url("https://mods.example/mod.khmod"));
        assert!(!is_git_repository_url(
            "https://mods.example/mod.PAK?download=1"
        ));
        assert!(!is_git_repository_url("https://mods.example/mod.days"));
        assert!(!is_git_repository_url("https://mods.example/mod.recoded"));
    }
}
