//! Installs a game with the installer that its author publishes on GitHub.

use moogle_product_catalog::{PublishedSetup, product_by_id};
use serde::Serialize;
use std::path::Path;
use tauri::Manager as _;
use tauri_plugin_opener::OpenerExt;

use crate::downloads::release_file::{download, last_release, mark_as_downloaded};
use crate::imports::jobs::Job;
use crate::imports::{Output, Request, worker};
use crate::tools::open_program;

type Result<T> = std::result::Result<T, String>;

const FOLDER: &str = "port-setup";

/// How the interface helps to get a game that is not in the stores.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Download {
    /// The installer is downloaded and opened.
    Setup,
    /// It only works on Windows. On the other systems its page is opened.
    Page,
}

pub(crate) fn way_to_get(setup: Option<&PublishedSetup>) -> Option<Download> {
    setup.map(|_| {
        if cfg!(windows) {
            Download::Setup
        } else {
            Download::Page
        }
    })
}

fn setup_of(product: &str) -> Result<&'static PublishedSetup> {
    product_by_id(product)
        .and_then(|product| product.setup.as_ref())
        .ok_or_else(|| "This game has no installer".into())
}

/// Downloads the last installer to a folder, and returns its name.
pub(crate) fn fetch(
    product: &str,
    folder: &Path,
    progress: &dyn Fn(&str, u64, Option<u64>),
) -> Result<String> {
    let setup = setup_of(product)?;
    progress("connecting", 0, None);
    let release = last_release(setup.repository)?;
    let file = release
        .file(setup.file)
        .map_err(|error| error.to_string())?;
    let output = folder.join(&file.name);
    download(setup.repository, file, &output, &|done, total| {
        progress("downloading", done, Some(total));
    })?;
    mark_as_downloaded(&output, &file.url);
    Ok(file.name.clone())
}

#[tauri::command]
pub async fn install_port(
    app: tauri::AppHandle,
    product_id: String,
    operation_id: String,
) -> Result<()> {
    if !cfg!(windows) {
        return Err("This installer only works on Windows".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        setup_of(&product_id)?;
        let job = Job::start(&app, operation_id)?;
        let cache = app.path().app_cache_dir();
        let folder = cache.map_err(|error| error.to_string())?.join(FOLDER);
        empty(&folder)?;
        let directory = folder.clone();
        let Output::PortSetup(name) = worker(
            &job,
            Request::PortSetup {
                product_id,
                directory,
            },
        )?
        else {
            return Err("Unexpected worker result".into());
        };
        job.commit()?;
        open_program(&folder.join(name), &folder)
    })
    .await
    .map_err(|error| error.to_string())?
}

/// The installer stays here while it is open, so it is deleted the next time.
fn empty(folder: &Path) -> Result<()> {
    if folder.exists() {
        std::fs::remove_dir_all(folder).map_err(|_| "The installer is already open")?;
    }
    std::fs::create_dir_all(folder).map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn open_port_page(app: tauri::AppHandle, product_id: String) -> Result<()> {
    let repository = setup_of(&product_id)?.repository;
    let url = format!("https://github.com/{repository}/releases/latest");
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_games_with_an_installer_offer_it() {
        assert!(setup_of("kh-days-port").is_ok());
        for product in ["kh-1.5-2.5", "kh-coded-port", "other"] {
            assert!(setup_of(product).is_err(), "{product}");
        }
        let expected = if cfg!(windows) {
            Download::Setup
        } else {
            Download::Page
        };
        let days = setup_of("kh-days-port").ok();
        assert_eq!(way_to_get(days), Some(expected));
        assert_eq!(way_to_get(None), None);
    }

    #[test]
    fn the_last_installer_is_deleted() {
        let temp = tempfile::tempdir().unwrap();
        let folder = temp.path().join(FOLDER);
        empty(&folder).unwrap();
        std::fs::write(folder.join("Setup-0.1.exe"), "old").unwrap();
        empty(&folder).unwrap();
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 0);
    }
}
