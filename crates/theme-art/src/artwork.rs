//! The picture of a theme, and its copy on this computer.

use image::{DynamicImage, ImageFormat};
use std::path::{Path, PathBuf};

use crate::catalog::{THEME_ART, ThemeArt};
use crate::error::{ArtError, Result};
use crate::files::{read_file, save};
use crate::launcher::from_launcher;
use crate::picture::{encode, format};
use crate::public::from_public;

/// Raise it when a crop or a source changes, so older copies are not used.
const CACHE_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Origin {
    /// Read from the installed game.
    Launcher,
    /// Read from a public picture.
    Public,
}

impl Origin {
    fn name(self) -> &'static str {
        match self {
            Self::Launcher => "launcher",
            Self::Public => "public",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Artwork {
    pub bytes: Vec<u8>,
    pub mime: &'static str,
    /// If the game is installed later, it has a better one.
    pub replaceable: bool,
}

fn entry(theme: &str) -> Result<&'static ThemeArt> {
    THEME_ART
        .iter()
        .find(|entry| entry.theme == theme)
        .ok_or(ArtError::Invalid("unknown theme"))
}

/// Returns the picture that was kept before.
pub fn cached(theme: &str, cache: &Path) -> Result<Option<Artwork>> {
    let entry = entry(theme)?;
    Ok([Origin::Launcher, Origin::Public]
        .into_iter()
        .find_map(|origin| {
            let bytes = read_file(&cache_file(cache, entry, origin)).ok()?;
            artwork(bytes, entry, origin).ok()
        }))
}

/// Returns the best picture that is available, and keeps it for the next start.
///
/// `installations` are the folders of the collections, and `steam_roots` the ones of Steam.
pub fn load(
    theme: &str,
    cache: &Path,
    installations: &[PathBuf],
    steam_roots: &[PathBuf],
) -> Result<Artwork> {
    let entry = entry(theme)?;
    let stored = cached(theme, cache)?;
    if let Some(art) = stored.as_ref().filter(|art| !art.replaceable) {
        return Ok(art.clone());
    }
    if let Some(launcher) = &entry.launcher
        && let Some(picture) = installations
            .iter()
            .find_map(|root| from_launcher(root, launcher).ok().flatten())
    {
        return store(&picture, cache, entry, Origin::Launcher);
    }
    match stored {
        Some(art) => Ok(art),
        None => store(
            &from_public(&entry.public, steam_roots)?,
            cache,
            entry,
            Origin::Public,
        ),
    }
}

fn cache_file(cache: &Path, entry: &ThemeArt, origin: Origin) -> PathBuf {
    cache.join(format!(
        "{}-{}-v{CACHE_VERSION}.img",
        entry.theme,
        origin.name()
    ))
}

fn artwork(bytes: Vec<u8>, entry: &ThemeArt, origin: Origin) -> Result<Artwork> {
    let mime = match format(&bytes) {
        Some(ImageFormat::Jpeg) => "image/jpeg",
        Some(ImageFormat::Png) => "image/png",
        _ => return Err(ArtError::Invalid("stored picture format")),
    };
    Ok(Artwork {
        bytes,
        mime,
        replaceable: origin == Origin::Public && entry.launcher.is_some(),
    })
}

fn store(
    picture: &DynamicImage,
    cache: &Path,
    entry: &ThemeArt,
    origin: Origin,
) -> Result<Artwork> {
    let art = artwork(encode(picture)?, entry, origin)?;
    // The picture is still usable in this session when the cache is not writable.
    let _ = save(&art.bytes, cache, &cache_file(cache, entry, origin));
    Ok(art)
}
