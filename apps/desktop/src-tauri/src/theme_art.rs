//! Theme artwork for the interface; see `moogle-theme-art` for its sources.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde::Serialize;
use std::path::PathBuf;
use tauri::Manager;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ThemeArtResponse {
    url: String,
    /// Ask again once more games are installed.
    replaceable: bool,
}

/// Without `installations` only a stored picture is returned, which keeps the
/// start of the application free of game reads and downloads.
#[tauri::command]
pub async fn get_theme_art(
    app: tauri::AppHandle,
    theme: String,
    installations: Option<Vec<PathBuf>>,
) -> Result<Option<ThemeArtResponse>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let cache = app
            .path()
            .app_cache_dir()
            .map_err(|error| error.to_string())?
            .join("theme-art");
        let art = match installations {
            None => moogle_theme_art::cached(&theme, &cache),
            Some(installations) => moogle_theme_art::load(
                &theme,
                &cache,
                &installations,
                &moogle_store_steam::system_steam_roots(&crate::host::current_host()),
            )
            .map(Some),
        }
        .map_err(|error| error.to_string())?;
        Ok(art.map(|art| ThemeArtResponse {
            url: format!("data:{};base64,{}", art.mime, STANDARD.encode(art.bytes)),
            replaceable: art.replaceable,
        }))
    })
    .await
    .map_err(|error| error.to_string())?
}
