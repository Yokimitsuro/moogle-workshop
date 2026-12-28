//! Opens, crops and saves pictures.

use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, ImageFormat, ImageReader, Limits};
use std::io::Cursor;

use crate::catalog::Crop;
use crate::error::{ArtError, Result};

const MAX_SIDE: u32 = 900;
const JPEG_QUALITY: u8 = 86;

pub(crate) fn decode(bytes: &[u8]) -> Result<DynamicImage> {
    let mut limits = Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    limits.max_alloc = Some(128 * 1024 * 1024);
    let format = format(bytes).ok_or(ArtError::Invalid("picture format"))?;
    let mut reader = ImageReader::with_format(Cursor::new(bytes), format);
    reader.limits(limits);
    Ok(reader.decode()?)
}

pub(crate) fn format(bytes: &[u8]) -> Option<ImageFormat> {
    if bytes.starts_with(b"\xff\xd8\xff") {
        Some(ImageFormat::Jpeg)
    } else if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some(ImageFormat::Png)
    } else {
        None
    }
}

pub(crate) fn cut(picture: DynamicImage, crop: Crop) -> Result<DynamicImage> {
    let fits = |start: u32, size: u32, limit: u32| {
        size > 0 && start.checked_add(size).is_some_and(|end| end <= limit)
    };
    if !fits(crop.x, crop.width, picture.width()) || !fits(crop.y, crop.height, picture.height()) {
        return Err(ArtError::Invalid("picture is smaller than its crop"));
    }
    Ok(picture.crop_imm(crop.x, crop.y, crop.width, crop.height))
}

pub(crate) fn encode(picture: &DynamicImage) -> Result<Vec<u8>> {
    let picture = if picture.width().max(picture.height()) > MAX_SIDE {
        picture.resize(MAX_SIDE, MAX_SIDE, FilterType::Lanczos3)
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
