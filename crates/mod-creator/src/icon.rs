//! The picture of a mod.

use base64::{Engine, engine::general_purpose::STANDARD};
use moogle_mod_package::{MAX_ICON_BYTES, image_mime};
use serde::Serialize;
use std::fs::File;
use std::io::Read;
use std::path::Path;

use crate::error::{Error, Result};

const MAX_PIXELS: usize = 2_000_000;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModIcon {
    pub path: String,
    /// The same picture as a `data:` address, to show it.
    pub image: String,
}

pub(crate) struct Picture {
    pub(crate) bytes: Vec<u8>,
    mime: &'static str,
}

impl Picture {
    pub(crate) fn extension(&self) -> &'static str {
        match self.mime {
            "image/png" => "png",
            "image/jpeg" => "jpg",
            _ => "webp",
        }
    }
}

pub(crate) fn read(path: &Path) -> Result<Picture> {
    let mut bytes = Vec::new();
    File::open(path)
        .and_then(|file| file.take(MAX_ICON_BYTES + 1).read_to_end(&mut bytes))
        .map_err(|_| Error::Icon)?;
    if bytes.len() as u64 > MAX_ICON_BYTES {
        return Err(Error::Icon);
    }
    let mime = image_mime(&bytes, MAX_PIXELS).ok_or(Error::Icon)?;
    Ok(Picture { bytes, mime })
}

/// Reads the picture that the person chose. It must be a small PNG, JPG or WebP.
pub fn read_icon(path: &Path) -> Result<ModIcon> {
    let picture = read(path)?;
    Ok(ModIcon {
        path: path.to_string_lossy().into_owned(),
        image: format!(
            "data:{};base64,{}",
            picture.mime,
            STANDARD.encode(picture.bytes)
        ),
    })
}
