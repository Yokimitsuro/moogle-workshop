//! What the interface can ask for.

use reqwest::StatusCode;
use serde::Serialize;
use tauri::Manager;

use super::listing::{Catalog, listed_topics};
use super::{Listing, Result};
use crate::github::search::{find, search};
use crate::github::{checked_repository, client, file_url, picture, picture_text, unreachable};

#[derive(Debug, Serialize)]
pub struct CatalogDetails {
    icon: Option<String>,
    /// A mod needs a `mod.yml`, except in the games whose mods are only folders. The others,
    /// such as mods with their own installer, are used from their page.
    importable: bool,
}

/// The mods of every supported game.
#[tauri::command]
pub async fn mod_catalog(app: tauri::AppHandle, refresh: bool) -> Result<Catalog> {
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<Listing>()
            .load(refresh, || Catalog::new(find(&listed_topics(), &search)?))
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
        let catalog = app.state::<Listing>().last()?;
        let needs_recipe = catalog.is_none_or(|catalog| catalog.needs_recipe(repository));
        std::thread::scope(|scope| {
            let icon = scope.spawn(|| picture(repository));
            let manifest = client()?
                .head(file_url(repository, "mod.yml"))
                .send()
                .map_err(unreachable)?;
            let icon = icon.join().ok().flatten();
            Ok(CatalogDetails {
                icon: icon.as_deref().and_then(picture_text),
                // Any other answer proves nothing; the import explains its problem.
                importable: !needs_recipe || manifest.status() != StatusCode::NOT_FOUND,
            })
        })
    })
    .await
    .map_err(|error| error.to_string())?
}
