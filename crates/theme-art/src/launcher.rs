//! Takes a picture from the launcher of an installed collection.

use image::DynamicImage;
use moogle_formats_pc_package::{Bundle, Index, path_hash};
use std::fs::File;
use std::path::{Path, PathBuf};

use crate::catalog::{Asset, LauncherArt};
use crate::error::{ArtError, Result};
use crate::picture::cut;
use crate::tim2;

const MAX_ASSET: u32 = 32 * 1024 * 1024;

pub(crate) fn from_launcher(root: &Path, art: &LauncherArt) -> Result<Option<DynamicImage>> {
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
