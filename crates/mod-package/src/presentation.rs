//! Optional, bounded presentation data. Never interpreted as HTML or mod payload.

use std::fs::File;
use std::io::Read;
use zip::ZipArchive;

use crate::{ModPackage, PackageError};

pub const MAX_ICON_BYTES: u64 = 2 * 1024 * 1024;

#[derive(Clone)]
pub struct PresentationImage {
    pub name: String,
    pub mime: &'static str,
    pub bytes: Vec<u8>,
}

pub struct PackagePresentation {
    pub description: Option<String>,
    pub icon: Option<PresentationImage>,
    pub previews: Vec<PresentationImage>,
}

/// Raster signatures plus decoded dimensions. No SVG, HTML, URLs or native codecs.
pub fn image_mime(bytes: &[u8], max_pixels: usize) -> Option<&'static str> {
    let mime = if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        "image/png"
    } else if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
        "image/jpeg"
    } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        "image/webp"
    } else {
        return None;
    };
    let size = imagesize::blob_size(bytes).ok()?;
    if size.width == 0
        || size.height == 0
        || size.width > 8192
        || size.height > 8192
        || size.width.checked_mul(size.height)? > max_pixels
    {
        return None;
    }
    Some(mime)
}

impl ModPackage {
    /// Reads only optional media entries, never unpacking the package or game.
    pub fn presentation(
        &self,
        include_previews: bool,
    ) -> Result<PackagePresentation, PackageError> {
        let mut archive = ZipArchive::new(File::open(self.path())?)?;
        let mut names = archive
            .file_names()
            .map(str::to_owned)
            .filter(|name| {
                let lower = name.to_ascii_lowercase();
                lower.starts_with("media/")
                    && [".png", ".jpg", ".jpeg", ".webp"]
                        .iter()
                        .any(|extension| lower.ends_with(extension))
            })
            .collect::<Vec<_>>();
        // Look for an actual icon first, even if other media sorts before it.
        names.sort_by_key(|name| (!is_icon_name(name), name.clone()));
        let mut icon = None;
        let mut previews = Vec::new();
        let mut attempted = 0;
        let mut remaining = 8 * 1024 * 1024_u64;
        for name in names {
            let is_icon = is_icon_name(&name);
            if is_icon && icon.is_some() || !is_icon && (!include_previews || previews.len() == 3) {
                continue;
            }
            let limit: u64 = if is_icon {
                MAX_ICON_BYTES
            } else {
                2 * 1024 * 1024
            };
            let mut entry = archive.by_name(&name)?;
            if entry.size() > limit {
                continue;
            }
            if attempted == 16 || entry.size() > remaining {
                break;
            }
            attempted += 1;
            remaining -= entry.size();
            let mut bytes = Vec::new();
            if entry
                .by_ref()
                .take(limit + 1)
                .read_to_end(&mut bytes)
                .is_err()
                || bytes.len() as u64 > limit
            {
                continue;
            }
            let Some(mime) = image_mime(&bytes, if is_icon { 2_000_000 } else { 8_000_000 }) else {
                continue;
            };
            let image = PresentationImage { name, mime, bytes };
            if is_icon {
                icon = Some(image);
            } else {
                previews.push(image);
            }
        }
        Ok(PackagePresentation {
            description: self
                .manifest()
                .description
                .as_ref()
                .map(|text| text.chars().take(16_384).collect()),
            icon,
            previews,
        })
    }
}

fn is_icon_name(name: &str) -> bool {
    name.rsplit('/')
        .next()
        .unwrap_or("")
        .split('.')
        .next()
        .is_some_and(|stem| stem.eq_ignore_ascii_case("icon"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png_header(width: u32, height: u32) -> Vec<u8> {
        let mut bytes = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        bytes.extend(width.to_be_bytes());
        bytes.extend(height.to_be_bytes());
        bytes.resize(64, 0); // Header fixture only; browser decoding is a separate boundary.
        bytes
    }

    #[test]
    fn raster_type_and_pixel_limits_are_checked_before_display() {
        assert_eq!(image_mime(&png_header(32, 32), 1024), Some("image/png"));
        assert_eq!(image_mime(&png_header(32, 33), 1024), None);
        assert_eq!(image_mime(&png_header(0, 32), 1024), None);
        assert_eq!(image_mime(&png_header(8193, 1), usize::MAX), None);
        assert_eq!(image_mime(b"<svg onload='alert(1)'/>", 1024), None);
        assert_eq!(image_mime(b"\x89PNG\r\n\x1a\n", 1024), None);
    }
}
