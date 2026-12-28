//! Takes a picture from the files of Steam, or from a public address.

use image::DynamicImage;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::catalog::{PublicArt, PublicSource};
use crate::error::{ArtError, Result};
use crate::files::{read_all, read_file};
use crate::picture::{cut, decode};

const STEAM_PICTURES: &str = "https://shared.akamai.steamstatic.com/store_item_assets/steam/apps";

pub(crate) fn from_public(art: &PublicArt, steam_roots: &[PathBuf]) -> Result<DynamicImage> {
    let bytes = match art.source {
        PublicSource::Steam { app_id } => {
            let cached = steam_roots
                .iter()
                .flat_map(|root| steam_cache_files(root, app_id))
                .find_map(|path| read_file(&path).ok());
            match cached {
                Some(bytes) => bytes,
                None => download(&format!("{STEAM_PICTURES}/{app_id}/library_hero.jpg"), None)?,
            }
        }
        PublicSource::Address { url, sha256 } => download(url, sha256)?,
    };
    let picture = decode(&bytes)?;
    match art.crop {
        Some(crop) => cut(picture, crop),
        None => Ok(picture),
    }
}

/// Steam has used all of these layouts for the same picture.
fn steam_cache_files(root: &Path, app_id: u32) -> Vec<PathBuf> {
    let library = root.join("appcache").join("librarycache");
    let product = library.join(app_id.to_string());
    let mut files = vec![
        product.join("library_hero.jpg"),
        library.join(format!("{app_id}_library_hero.jpg")),
    ];
    if let Ok(entries) = std::fs::read_dir(product) {
        files.extend(
            entries
                .filter_map(|entry| Some(entry.ok()?.path().join("library_hero.jpg")))
                .take(16),
        );
    }
    files.retain(|path| path.is_file());
    files
}

fn download(url: &str, sha256: Option<&str>) -> Result<Vec<u8>> {
    let response = reqwest::blocking::Client::builder()
        .user_agent("MoogleWorkshop/0.1")
        .https_only(true)
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(30))
        .redirect(reqwest::redirect::Policy::none())
        .build()?
        .get(url)
        .send()?
        .error_for_status()?;
    let bytes = read_all(response)?;
    let digest = Sha256::digest(&bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    if sha256.is_some_and(|expected| expected != digest) {
        return Err(ArtError::Invalid("the public picture has changed"));
    }
    Ok(bytes)
}
