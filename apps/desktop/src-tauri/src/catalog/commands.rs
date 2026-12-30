//! What the interface can ask for.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use moogle_mod_package::{MAX_ICON_BYTES, image_mime};
use reqwest::StatusCode;
use serde::Serialize;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::Manager;
use tauri_plugin_opener::OpenerExt;

use super::Result;
use super::github::{body, checked_repository, client, get, search};
use super::listing::{Catalog, listed_topics, load};

const FRESH: Duration = Duration::from_secs(15 * 60);

#[derive(Debug, Serialize)]
pub struct CatalogDetails {
    icon: Option<String>,
    /// A mod needs a `mod.yml`, except in the games whose mods are only folders. The others,
    /// such as mods with their own installer, are used from their page.
    importable: bool,
}

#[derive(Default)]
pub struct Listing(Mutex<Option<(Instant, Catalog)>>);

/// The mods of every supported game. They are kept for some minutes, so opening
/// the catalog again is immediate and does not use up GitHub's searches.
#[tauri::command]
pub async fn mod_catalog(app: tauri::AppHandle, refresh: bool) -> Result<Catalog> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<Listing>();
        let mut listing = state.0.lock().map_err(|error| error.to_string())?;
        if let Some((loaded, catalog)) = listing.as_ref()
            && !refresh
            && loaded.elapsed() < FRESH
        {
            return Ok(catalog.clone());
        }
        let catalog = load(&listed_topics(), &search)?;
        *listing = Some((Instant::now(), catalog.clone()));
        Ok(catalog)
    })
    .await
    .map_err(|error| error.to_string())?
}

/// Read when the card of a mod comes into view.
#[tauri::command]
pub async fn mod_catalog_details(
    app: tauri::AppHandle,
    repository: String,
) -> Result<CatalogDetails> {
    tauri::async_runtime::spawn_blocking(move || {
        let repository = checked_repository(&repository)?;
        let needs_recipe = {
            let state = app.state::<Listing>();
            let listing = state.0.lock().map_err(|error| error.to_string())?;
            let catalog = listing.as_ref().map(|(_, catalog)| catalog);
            catalog.is_none_or(|catalog| catalog.needs_recipe(repository))
        };
        let file = |name| format!("https://raw.githubusercontent.com/{repository}/HEAD/{name}");
        std::thread::scope(|scope| {
            let icon = scope.spawn(|| icon(&file("icon.png")));
            let manifest = client()?
                .head(file("mod.yml"))
                .send()
                .map_err(|error| format!("GitHub could not be reached: {error}"))?;
            Ok(CatalogDetails {
                // A missing or unreadable picture is normal.
                icon: icon.join().ok().and_then(Result::ok).flatten(),
                // Any other answer proves nothing; the import explains its problem.
                importable: !needs_recipe || manifest.status() != StatusCode::NOT_FOUND,
            })
        })
    })
    .await
    .map_err(|error| error.to_string())?
}

/// The mods keep their picture in `icon.png`.
fn icon(url: &str) -> Result<Option<String>> {
    let bytes = body(get(url)?, MAX_ICON_BYTES)?;
    Ok(image_mime(&bytes, 8_000_000)
        .map(|mime| format!("data:{mime};base64,{}", STANDARD.encode(bytes))))
}

#[tauri::command]
pub async fn open_catalog_mod(app: tauri::AppHandle, repository: String) -> Result<()> {
    // The page is always GitHub's; the interface never passes an address.
    let url = format!("https://github.com/{}", checked_repository(&repository)?);
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|error| error.to_string())
}
