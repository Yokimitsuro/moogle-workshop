//! IMGD: one image, with its palette.

use crate::MAX_SOURCE_BYTES;
use crate::bytes::{put_u16, put_u32, read_u16, read_u32};
use crate::decode::{Image, Pixels};
use crate::error::ImageError;
use crate::swizzle::{swizzle_indexed4, swizzle_indexed8};

pub(crate) const MAGIC: &[u8; 4] = b"IMGD";
pub(crate) const HEADER_SIZE: usize = 0x40;
/// How the PS2 stores the pixels.
const RGBA: u16 = 0;
const INDEXED8: u16 = 19;
const INDEXED4: u16 = 20;

/// Checks that an image has everything that it declares, and nothing else.
pub fn validate_imgd(bytes: &[u8]) -> Result<(), ImageError> {
    if bytes.len() < HEADER_SIZE || &bytes[..4] != MAGIC {
        return Err(ImageError::InvalidImgd("missing header".into()));
    }
    if read_u32(bytes, 4)? != 0x100 {
        return Err(ImageError::InvalidImgd("unsupported version".into()));
    }
    let bitmap_offset = read_u32(bytes, 8)? as usize;
    let bitmap_len = read_u32(bytes, 12)? as usize;
    let palette_offset = read_u32(bytes, 16)? as usize;
    let palette_len = read_u32(bytes, 20)? as usize;
    let width = read_u16(bytes, 0x1c)? as usize;
    let height = read_u16(bytes, 0x1e)? as usize;
    if width == 0 || height == 0 || bitmap_offset < HEADER_SIZE {
        return Err(ImageError::InvalidImgd(
            "invalid dimensions or offsets".into(),
        ));
    }
    let bitmap_end = bitmap_offset
        .checked_add(bitmap_len)
        .ok_or_else(|| ImageError::InvalidImgd("bitmap range overflow".into()))?;
    let palette_end = palette_offset
        .checked_add(palette_len)
        .ok_or_else(|| ImageError::InvalidImgd("palette range overflow".into()))?;
    if bitmap_end > bytes.len()
        || palette_end > bytes.len()
        || palette_offset < bitmap_end
        || palette_end != bytes.len()
    {
        return Err(ImageError::InvalidImgd(
            "payload ranges are inconsistent".into(),
        ));
    }
    let pixels = width
        .checked_mul(height)
        .ok_or_else(|| ImageError::InvalidImgd("dimension overflow".into()))?;
    let (expected_bitmap, expected_palette) = match read_u16(bytes, 0x26)? {
        RGBA => (pixels.checked_mul(4), 0),
        INDEXED8 => (Some(pixels), 256 * 4),
        INDEXED4 => (
            width
                .checked_add(1)
                .and_then(|value| value.checked_div(2))
                .and_then(|stride| stride.checked_mul(height)),
            16 * 4,
        ),
        format => {
            return Err(ImageError::InvalidImgd(format!(
                "unsupported pixel format {format}"
            )));
        }
    };
    if expected_bitmap != Some(bitmap_len) || palette_len != expected_palette {
        return Err(ImageError::InvalidImgd(
            "payload length does not match the declared image".into(),
        ));
    }
    Ok(())
}

pub(crate) fn encode(image: Image, swizzled: bool) -> Result<Vec<u8>, ImageError> {
    let width = dimension(image.width, "width")?;
    let height = dimension(image.height, "height")?;
    let (mut bitmap, palette, format, image_type) = match image.pixels {
        Pixels::Indexed4 { data, palette } => {
            let data = if swizzled {
                swizzle_indexed4(data, width as usize, height as usize)?
            } else {
                data.into_iter().map(|value| value.rotate_left(4)).collect()
            };
            (data, encode_palette(palette, true), INDEXED4, 4_u16)
        }
        Pixels::Indexed8 { data, palette } => {
            let data = if swizzled {
                swizzle_indexed8(data, width as usize, height as usize)?
            } else {
                data
            };
            (data, encode_palette(palette, false), INDEXED8, 5_u16)
        }
        Pixels::Rgba(data) => (data, Vec::new(), RGBA, 3_u16),
    };
    if bitmap.len() > MAX_SOURCE_BYTES || palette.len() > MAX_SOURCE_BYTES {
        return Err(ImageError::TooLarge);
    }
    let bitmap_len = u32::try_from(bitmap.len()).map_err(|_| ImageError::TooLarge)?;
    let palette_offset = HEADER_SIZE
        .checked_add(bitmap.len())
        .ok_or(ImageError::TooLarge)?;
    let total = palette_offset
        .checked_add(palette.len())
        .ok_or(ImageError::TooLarge)?;
    if total > MAX_SOURCE_BYTES + HEADER_SIZE {
        return Err(ImageError::TooLarge);
    }
    let mut output = vec![0; HEADER_SIZE];
    output[0..4].copy_from_slice(MAGIC);
    put_u32(&mut output, 4, 0x100);
    put_u32(&mut output, 8, HEADER_SIZE as u32);
    put_u32(&mut output, 12, bitmap_len);
    put_u32(&mut output, 16, palette_offset as u32);
    put_u32(&mut output, 20, palette.len() as u32);
    put_u32(&mut output, 0x18, u32::MAX);
    put_u16(&mut output, 0x1c, width);
    put_u16(&mut output, 0x1e, height);
    put_u16(&mut output, 0x20, dimension_power(width as u32));
    put_u16(&mut output, 0x22, dimension_power(height as u32));
    put_u16(&mut output, 0x24, width / 64);
    put_u16(&mut output, 0x26, format);
    put_u32(&mut output, 0x28, u32::MAX);
    put_u16(&mut output, 0x2c, if format == INDEXED4 { 8 } else { 16 });
    put_u16(&mut output, 0x2e, if format == INDEXED4 { 2 } else { 16 });
    put_u16(&mut output, 0x30, 1);
    put_u16(&mut output, 0x32, if format == RGBA { 19 } else { 0 });
    put_u16(&mut output, 0x34, image_type);
    put_u16(&mut output, 0x36, if format == RGBA { 0 } else { 3 });
    put_u32(&mut output, 0x3c, 3 | if swizzled { 4 } else { 0 });
    output.append(&mut bitmap);
    output.extend_from_slice(&palette);
    validate_imgd(&output)?;
    Ok(output)
}

fn dimension(value: u32, name: &str) -> Result<u16, ImageError> {
    match u16::try_from(value) {
        Ok(value) if value != 0 => Ok(value),
        _ => Err(ImageError::InvalidImgd(format!(
            "{name} is outside the IMGD range"
        ))),
    }
}

/// The PS2 has half the levels of transparency, and keeps large palettes in another order.
fn encode_palette(mut rgba: Vec<u8>, four_bit: bool) -> Vec<u8> {
    for alpha in rgba.iter_mut().skip(3).step_by(4) {
        *alpha = (*alpha).div_ceil(2);
    }
    if four_bit {
        return rgba;
    }
    let mut reordered = vec![0; rgba.len()];
    for index in 0..256 {
        let destination = (index & 0xe7) | ((index & 0x10) >> 1) | ((index & 0x08) << 1);
        reordered[destination * 4..destination * 4 + 4]
            .copy_from_slice(&rgba[index * 4..index * 4 + 4]);
    }
    reordered
}

/// The power of two where a side fits.
fn dimension_power(value: u32) -> u16 {
    let mut power = 1_u16;
    while value > (1_u32 << power) {
        power += 1;
    }
    power
}
