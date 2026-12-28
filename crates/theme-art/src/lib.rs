//! Theme artwork for the desktop interface.
//!
//! The repository and the installers contain no game artwork. A picture is read
//! from the launcher of an installed collection when possible. Otherwise it is
//! taken from Steam's local image cache or from one fixed public address. The
//! result is cropped, encoded again and kept in the application cache.
mod catalog;
mod tim2;

pub use catalog::{Asset, Crop, LauncherArt, PublicArt, PublicSource, THEME_ART, ThemeArt};

use image::{DynamicImage, ImageFormat, ImageReader, Limits, codecs::jpeg::JpegEncoder};
use moogle_formats_pc_package::{Bundle, Index, path_hash};
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::{Cursor, Read, Write},
    path::{Path, PathBuf},
    time::Duration,
};
use thiserror::Error;

/// Raise it when a crop or a source changes, so older copies are not reused.
const CACHE_VERSION: u32 = 1;
const MAX_ASSET: u32 = 32 * 1024 * 1024;
const MAX_FILE: u64 = 4 * 1024 * 1024;
const MAX_SIDE: u32 = 900;
const JPEG_QUALITY: u8 = 86;

#[derive(Debug, Error)]
pub enum ArtError {
    #[error("theme artwork I/O: {0}")]
    Io(#[from] std::io::Error),
    #[error("theme artwork package: {0}")]
    Package(#[from] moogle_formats_pc_package::PackageError),
    #[error("theme artwork picture: {0}")]
    Image(#[from] image::ImageError),
    #[error("theme artwork download: {0}")]
    Network(#[from] reqwest::Error),
    #[error("invalid theme artwork: {0}")]
    Invalid(&'static str),
}
type Result<T> = std::result::Result<T, ArtError>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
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
    /// Whether an installed game could still provide a better picture.
    pub replaceable: bool,
}

fn entry(theme: &str) -> Result<&'static ThemeArt> {
    THEME_ART
        .iter()
        .find(|entry| entry.theme == theme)
        .ok_or(ArtError::Invalid("unknown theme"))
}

/// Returns a stored picture without reading games or using the network.
pub fn cached(theme: &str, cache: &Path) -> Result<Option<Artwork>> {
    let entry = entry(theme)?;
    Ok([Origin::Launcher, Origin::Public]
        .into_iter()
        .find_map(|origin| {
            let bytes = read_bounded(&cache_file(cache, entry, origin)).ok()?;
            artwork(bytes, entry, origin).ok()
        }))
}

/// Returns the best available picture, storing it for the next start.
///
/// `installations` are the folders of installed collections and `steam_roots`
/// the folders of the Steam client. Both are only read.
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

fn from_launcher(root: &Path, art: &LauncherArt) -> Result<Option<DynamicImage>> {
    let Some(hed) = launcher_index(root, art.package) else {
        return Ok(None);
    };
    let mut package = File::open(hed.with_extension("pkg"))?;
    let index = Index::read(&mut File::open(&hed)?, package.metadata()?.len())?;
    let key = match art.asset {
        Asset::Path(path) => path_hash(path),
        Asset::Key(key) => key.to_be_bytes(),
    };
    let Some(entry) = index.entries().iter().find(|entry| entry.hash == key) else {
        return Ok(None);
    };
    if entry.original_size > MAX_ASSET {
        return Err(ArtError::Invalid("launcher picture size"));
    }
    let bundle = Bundle::read(&mut package, entry)?;
    let mut bytes = Vec::with_capacity(entry.original_size as usize);
    bundle.copy_decoded_base(&mut package, &mut bytes, &mut |_, _| true)?;
    // The launcher draws these pictures as opaque; what alpha they carry is noise.
    let picture = DynamicImage::from(tim2::decode(&bytes)?).to_rgb8();
    cut(picture.into(), art.crop).map(Some)
}

/// Steam keeps the launcher package in `Image`; other editions use a language folder.
fn launcher_index(root: &Path, package: &str) -> Option<PathBuf> {
    let images = root.join("Image");
    let name = format!("{package}.hed");
    let direct = images.join(&name);
    if direct.is_file() {
        return Some(direct);
    }
    let mut nested = std::fs::read_dir(images)
        .ok()?
        .filter_map(|entry| Some(entry.ok()?.path().join(&name)))
        .filter(|path| path.is_file())
        .collect::<Vec<_>>();
    nested.sort();
    nested.into_iter().next()
}

fn from_public(art: &PublicArt, steam_roots: &[PathBuf]) -> Result<DynamicImage> {
    let bytes = match art.source {
        PublicSource::Steam { app_id } => steam_roots
            .iter()
            .flat_map(|root| steam_cache_files(root, app_id))
            .find_map(|path| read_bounded(&path).ok())
            .map_or_else(
                || {
                    download(
                        &format!(
                            "https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/{app_id}/library_hero.jpg"
                        ),
                        None,
                    )
                },
                Ok,
            )?,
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
    let bytes = bounded(response)?;
    let digest = Sha256::digest(&bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    if sha256.is_some_and(|expected| expected != digest) {
        return Err(ArtError::Invalid("the public picture has changed"));
    }
    Ok(bytes)
}

fn read_bounded(path: &Path) -> Result<Vec<u8>> {
    bounded(File::open(path)?)
}

fn bounded(input: impl Read) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    input.take(MAX_FILE + 1).read_to_end(&mut bytes)?;
    if bytes.is_empty() || bytes.len() as u64 > MAX_FILE {
        return Err(ArtError::Invalid("picture file size"));
    }
    Ok(bytes)
}

fn decode(bytes: &[u8]) -> Result<DynamicImage> {
    let mut limits = Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    limits.max_alloc = Some(128 * 1024 * 1024);
    let format = format(bytes).ok_or(ArtError::Invalid("picture format"))?;
    let mut reader = ImageReader::with_format(Cursor::new(bytes), format);
    reader.limits(limits);
    Ok(reader.decode()?)
}

fn format(bytes: &[u8]) -> Option<ImageFormat> {
    if bytes.starts_with(b"\xff\xd8\xff") {
        Some(ImageFormat::Jpeg)
    } else if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some(ImageFormat::Png)
    } else {
        None
    }
}

fn cut(picture: DynamicImage, crop: Crop) -> Result<DynamicImage> {
    let fits = |start: u32, size: u32, limit: u32| {
        size > 0 && start.checked_add(size).is_some_and(|end| end <= limit)
    };
    if !fits(crop.x, crop.width, picture.width()) || !fits(crop.y, crop.height, picture.height()) {
        return Err(ArtError::Invalid("picture is smaller than its crop"));
    }
    Ok(picture.crop_imm(crop.x, crop.y, crop.width, crop.height))
}

fn encode(picture: &DynamicImage) -> Result<Vec<u8>> {
    let picture = if picture.width().max(picture.height()) > MAX_SIDE {
        picture.resize(MAX_SIDE, MAX_SIDE, image::imageops::FilterType::Lanczos3)
    } else {
        picture.clone()
    };
    let mut bytes = Vec::new();
    let mut pixels = picture.to_rgba8();
    if pixels.pixels().all(|pixel| pixel.0[3] == u8::MAX) {
        JpegEncoder::new_with_quality(&mut bytes, JPEG_QUALITY).encode_image(&picture.to_rgb8())?;
    } else {
        // Hidden colors are not visible and only make the file larger.
        for pixel in pixels.pixels_mut().filter(|pixel| pixel.0[3] == 0) {
            pixel.0 = [0; 4];
        }
        pixels.write_to(&mut Cursor::new(&mut bytes), ImageFormat::Png)?;
    }
    Ok(bytes)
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

fn save(bytes: &[u8], cache: &Path, destination: &Path) -> Result<()> {
    std::fs::create_dir_all(cache)?;
    let mut temporary = tempfile::NamedTempFile::new_in(cache)?;
    temporary.write_all(bytes)?;
    temporary
        .persist(destination)
        .map_err(|error| error.error)?;
    Ok(())
}

#[cfg(test)]
mod tests;
