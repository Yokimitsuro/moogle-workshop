//! Independent, bounded encoder for the public KH2 IMGD, IMGZ and FAC formats.

use png::{BitDepth, ColorType, Decoder, Limits};
use std::collections::BTreeMap;
use std::io::Cursor;
use thiserror::Error;

const PNG_SIGNATURE: &[u8; 8] = b"\x89PNG\r\n\x1a\n";
const IMGD_MAGIC: &[u8; 4] = b"IMGD";
const IMGZ_MAGIC: &[u8; 4] = b"IMGZ";
const HEADER_SIZE: usize = 0x40;
const IMGZ_HEADER_SIZE: usize = 0x10;
const FAC_ALIGNMENT: usize = 0x800;
pub const MAX_SOURCE_BYTES: usize = 64 * 1024 * 1024;
const MAX_FAC_BYTES: usize = 512 * 1024 * 1024;
pub const MAX_IMGZ_BYTES: usize = 512 * 1024 * 1024;
pub const MAX_IMGZ_IMAGES: usize = 65_536;

#[derive(Debug, Error)]
pub enum ImageError {
    #[error("image source is neither PNG nor IMGD")]
    UnknownFormat,
    #[error("PNG decoding failed: {0}")]
    Png(#[from] png::DecodingError),
    #[error("unsupported PNG layout: {0}")]
    UnsupportedPng(String),
    #[error("invalid IMGD: {0}")]
    InvalidImgd(String),
    #[error("invalid IMGZ: {0}")]
    InvalidImgz(String),
    #[error("swizzled indexed images require dimensions aligned to PS2 pages")]
    InvalidSwizzleDimensions,
    #[error("image output exceeds the bounded size limit")]
    TooLarge,
    #[error("image operation cancelled")]
    Cancelled,
}

#[derive(Debug)]
enum Pixels {
    Indexed4 { data: Vec<u8>, palette: Vec<u8> },
    Indexed8 { data: Vec<u8>, palette: Vec<u8> },
    Rgba(Vec<u8>),
}

#[derive(Debug)]
struct Image {
    width: u32,
    height: u32,
    pixels: Pixels,
}

/// Converts a PNG to IMGD, or validates and preserves an existing IMGD.
pub fn compile_imgd(source: &[u8], swizzled: bool) -> Result<Vec<u8>, ImageError> {
    if source.starts_with(PNG_SIGNATURE) {
        return encode_imgd(decode_png(source)?, swizzled);
    }
    if source.starts_with(IMGD_MAGIC) {
        validate_imgd(source)?;
        return Ok(source.to_vec());
    }
    Err(ImageError::UnknownFormat)
}

/// Creates a FAC by aligning each validated IMGD payload to 0x800 bytes.
pub fn compile_fac(images: &[Vec<u8>]) -> Result<Vec<u8>, ImageError> {
    if images.is_empty() {
        return Err(ImageError::InvalidImgd(
            "a FAC must contain at least one image".into(),
        ));
    }
    let mut output = Vec::new();
    for image in images {
        validate_imgd(image)?;
        let next_len = output
            .len()
            .checked_add(image.len())
            .ok_or(ImageError::TooLarge)?;
        if next_len > MAX_FAC_BYTES {
            return Err(ImageError::TooLarge);
        }
        output.extend_from_slice(image);
        let aligned = output
            .len()
            .checked_add(FAC_ALIGNMENT - 1)
            .ok_or(ImageError::TooLarge)?
            / FAC_ALIGNMENT
            * FAC_ALIGNMENT;
        if aligned > MAX_FAC_BYTES {
            return Err(ImageError::TooLarge);
        }
        output.resize(aligned, 0);
    }
    Ok(output)
}

/// Replaces or appends selected IMGD entries in an existing IMGZ container.
///
/// Untouched images are preserved byte-for-byte. An append is accepted only at
/// the current end of the image list; sparse or duplicate indices are rejected.
pub fn patch_imgz(
    original: &[u8],
    replacements: &[(u32, Vec<u8>)],
    cancelled: &dyn Fn() -> bool,
) -> Result<Vec<u8>, ImageError> {
    if replacements.is_empty() {
        return Err(ImageError::InvalidImgz(
            "at least one replacement is required".into(),
        ));
    }
    if original.len() > MAX_IMGZ_BYTES {
        return Err(ImageError::TooLarge);
    }
    let mut images = read_imgz_images(original, cancelled)?;
    let mut ordered = BTreeMap::new();
    for (index, image) in replacements {
        check_cancelled(cancelled)?;
        validate_imgd(image)?;
        let index = usize::try_from(*index)
            .map_err(|_| ImageError::InvalidImgz("image index is out of range".into()))?;
        if index >= MAX_IMGZ_IMAGES {
            return Err(ImageError::InvalidImgz(
                "image index exceeds the bounded count".into(),
            ));
        }
        if ordered.insert(index, image.as_slice()).is_some() {
            return Err(ImageError::InvalidImgz(
                "an image index is replaced more than once".into(),
            ));
        }
    }
    for (index, image) in ordered {
        check_cancelled(cancelled)?;
        if index < images.len() {
            images[index] = image;
        } else if index == images.len() {
            images.push(image);
        } else {
            return Err(ImageError::InvalidImgz(
                "sparse image appends are not supported".into(),
            ));
        }
    }
    write_imgz(&images, cancelled)
}

fn read_imgz_images<'a>(
    bytes: &'a [u8],
    cancelled: &dyn Fn() -> bool,
) -> Result<Vec<&'a [u8]>, ImageError> {
    check_cancelled(cancelled)?;
    if bytes.len() < IMGZ_HEADER_SIZE || &bytes[..4] != IMGZ_MAGIC {
        return Err(ImageError::InvalidImgz("missing header".into()));
    }
    if read_u32(bytes, 4)? != 0x100 {
        return Err(ImageError::InvalidImgz("unsupported version".into()));
    }
    let directory_offset = usize::try_from(read_u32(bytes, 8)?)
        .map_err(|_| ImageError::InvalidImgz("directory offset is out of range".into()))?;
    let count = usize::try_from(read_u32(bytes, 12)?)
        .map_err(|_| ImageError::InvalidImgz("image count is out of range".into()))?;
    if count > MAX_IMGZ_IMAGES {
        return Err(ImageError::InvalidImgz(
            "image count exceeds the bounded limit".into(),
        ));
    }
    let directory_bytes = count.checked_mul(8).ok_or(ImageError::TooLarge)?;
    let directory_end = directory_offset
        .checked_add(directory_bytes)
        .ok_or(ImageError::TooLarge)?;
    if directory_offset < IMGZ_HEADER_SIZE || directory_end > bytes.len() {
        return Err(ImageError::InvalidImgz(
            "directory range is outside the container".into(),
        ));
    }
    let mut ranges = Vec::with_capacity(count);
    for index in 0..count {
        check_cancelled(cancelled)?;
        let entry = directory_offset + index * 8;
        let offset = usize::try_from(read_u32(bytes, entry)?)
            .map_err(|_| ImageError::InvalidImgz("image offset is out of range".into()))?;
        let length = usize::try_from(read_u32(bytes, entry + 4)?)
            .map_err(|_| ImageError::InvalidImgz("image length is out of range".into()))?;
        let end = offset.checked_add(length).ok_or(ImageError::TooLarge)?;
        if offset < directory_end || end > bytes.len() {
            return Err(ImageError::InvalidImgz(
                "image range is outside the container".into(),
            ));
        }
        ranges.push((offset, end));
    }
    let mut ordered_ranges = ranges.clone();
    ordered_ranges.sort_unstable();
    if ordered_ranges.windows(2).any(|pair| pair[0].1 > pair[1].0) {
        return Err(ImageError::InvalidImgz("image ranges overlap".into()));
    }
    let mut images = Vec::with_capacity(count);
    for (offset, end) in ranges {
        check_cancelled(cancelled)?;
        let image = &bytes[offset..end];
        validate_imgd(image).map_err(|error| {
            ImageError::InvalidImgz(format!("contained image is invalid: {error}"))
        })?;
        images.push(image);
    }
    Ok(images)
}

fn write_imgz(images: &[&[u8]], cancelled: &dyn Fn() -> bool) -> Result<Vec<u8>, ImageError> {
    if images.len() > MAX_IMGZ_IMAGES {
        return Err(ImageError::TooLarge);
    }
    let directory_bytes = images.len().checked_mul(8).ok_or(ImageError::TooLarge)?;
    let after_directory = IMGZ_HEADER_SIZE
        .checked_add(directory_bytes)
        .ok_or(ImageError::TooLarge)?;
    let base_offset = align_up(after_directory, 0x10)?;
    let payload_bytes = images.iter().try_fold(0_usize, |total, image| {
        total.checked_add(image.len()).ok_or(ImageError::TooLarge)
    })?;
    let output_size = base_offset
        .checked_add(payload_bytes)
        .ok_or(ImageError::TooLarge)?;
    if output_size > MAX_IMGZ_BYTES {
        return Err(ImageError::TooLarge);
    }
    let count = u32::try_from(images.len()).map_err(|_| ImageError::TooLarge)?;
    let mut output = vec![0; base_offset];
    output[..4].copy_from_slice(IMGZ_MAGIC);
    put_u32(&mut output, 4, 0x100);
    put_u32(&mut output, 8, IMGZ_HEADER_SIZE as u32);
    put_u32(&mut output, 12, count);
    let mut offset = base_offset;
    for (index, image) in images.iter().enumerate() {
        check_cancelled(cancelled)?;
        validate_imgd(image)?;
        let entry = IMGZ_HEADER_SIZE + index * 8;
        put_u32(
            &mut output,
            entry,
            u32::try_from(offset).map_err(|_| ImageError::TooLarge)?,
        );
        put_u32(
            &mut output,
            entry + 4,
            u32::try_from(image.len()).map_err(|_| ImageError::TooLarge)?,
        );
        output.extend_from_slice(image);
        offset = offset
            .checked_add(image.len())
            .ok_or(ImageError::TooLarge)?;
    }
    Ok(output)
}

fn align_up(value: usize, alignment: usize) -> Result<usize, ImageError> {
    value
        .checked_add(alignment - 1)
        .map(|value| value / alignment * alignment)
        .ok_or(ImageError::TooLarge)
}

fn check_cancelled(cancelled: &dyn Fn() -> bool) -> Result<(), ImageError> {
    if cancelled() {
        Err(ImageError::Cancelled)
    } else {
        Ok(())
    }
}

/// Performs strict structural validation before an existing IMGD is packaged.
pub fn validate_imgd(bytes: &[u8]) -> Result<(), ImageError> {
    if bytes.len() < HEADER_SIZE || &bytes[..4] != IMGD_MAGIC {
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
        0 => (pixels.checked_mul(4), 0),
        19 => (Some(pixels), 256 * 4),
        20 => (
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

fn decode_png(source: &[u8]) -> Result<Image, ImageError> {
    let mut decoder = Decoder::new(Cursor::new(source));
    decoder.set_limits(Limits {
        bytes: MAX_SOURCE_BYTES,
    });
    let mut reader = decoder.read_info()?;
    let output_size = reader.output_buffer_size().ok_or(ImageError::TooLarge)?;
    if output_size > MAX_SOURCE_BYTES {
        return Err(ImageError::TooLarge);
    }
    let palette = reader.info().palette.as_deref().map(<[u8]>::to_vec);
    let transparency = reader.info().trns.as_deref().map(<[u8]>::to_vec);
    let mut data = vec![0; output_size];
    let frame = reader.next_frame(&mut data)?;
    data.truncate(frame.buffer_size());
    let pixel_count = (frame.width as usize)
        .checked_mul(frame.height as usize)
        .ok_or(ImageError::TooLarge)?;
    let pixels = match (frame.color_type, frame.bit_depth) {
        (ColorType::Indexed, BitDepth::Four) => Pixels::Indexed4 {
            data,
            palette: expand_palette(palette, transparency, 16)?,
        },
        (ColorType::Indexed, BitDepth::Eight) => Pixels::Indexed8 {
            data,
            palette: expand_palette(palette, transparency, 256)?,
        },
        (ColorType::Rgb, BitDepth::Eight) => {
            if data.len() != pixel_count.checked_mul(3).ok_or(ImageError::TooLarge)? {
                return Err(ImageError::UnsupportedPng("invalid RGB payload".into()));
            }
            let mut rgba = Vec::with_capacity(pixel_count * 4);
            for pixel in data.as_chunks::<3>().0 {
                rgba.extend_from_slice(&[pixel[0], pixel[1], pixel[2], 255]);
            }
            Pixels::Rgba(rgba)
        }
        (ColorType::Rgba, BitDepth::Eight) => Pixels::Rgba(data),
        (color, depth) => {
            return Err(ImageError::UnsupportedPng(format!(
                "{color:?} with {depth:?} samples"
            )));
        }
    };
    Ok(Image {
        width: frame.width,
        height: frame.height,
        pixels,
    })
}

fn expand_palette(
    palette: Option<Vec<u8>>,
    transparency: Option<Vec<u8>>,
    color_count: usize,
) -> Result<Vec<u8>, ImageError> {
    let palette = palette.ok_or_else(|| ImageError::UnsupportedPng("missing palette".into()))?;
    if palette.len() % 3 != 0 || palette.len() / 3 > color_count {
        return Err(ImageError::UnsupportedPng("invalid palette".into()));
    }
    let transparency = transparency.unwrap_or_default();
    if transparency.len() > palette.len() / 3 {
        return Err(ImageError::UnsupportedPng(
            "transparency table exceeds the palette".into(),
        ));
    }
    let mut rgba = vec![0; color_count * 4];
    for alpha in rgba.iter_mut().skip(3).step_by(4) {
        *alpha = 255;
    }
    for (index, rgb) in palette.as_chunks::<3>().0.iter().enumerate() {
        rgba[index * 4..index * 4 + 3].copy_from_slice(rgb);
        rgba[index * 4 + 3] = transparency.get(index).copied().unwrap_or(255);
    }
    Ok(rgba)
}

fn encode_imgd(image: Image, swizzled: bool) -> Result<Vec<u8>, ImageError> {
    let width = u16::try_from(image.width)
        .ok()
        .filter(|value| *value != 0)
        .ok_or_else(|| ImageError::InvalidImgd("width is outside the IMGD range".into()))?;
    let height = u16::try_from(image.height)
        .ok()
        .filter(|value| *value != 0)
        .ok_or_else(|| ImageError::InvalidImgd("height is outside the IMGD range".into()))?;
    let (mut bitmap, palette, gs_format, image_type) = match image.pixels {
        Pixels::Indexed4 { data, palette } => {
            let data = if swizzled {
                swizzle_indexed4(data, width as usize, height as usize)?
            } else {
                data.into_iter().map(|value| value.rotate_left(4)).collect()
            };
            (data, encode_palette(palette, true), 20_u16, 4_u16)
        }
        Pixels::Indexed8 { data, palette } => {
            let data = if swizzled {
                swizzle_indexed8(data, width as usize, height as usize)?
            } else {
                data
            };
            (data, encode_palette(palette, false), 19_u16, 5_u16)
        }
        Pixels::Rgba(data) => (data, Vec::new(), 0_u16, 3_u16),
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
    output[0..4].copy_from_slice(IMGD_MAGIC);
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
    put_u16(&mut output, 0x26, gs_format);
    put_u32(&mut output, 0x28, u32::MAX);
    put_u16(&mut output, 0x2c, if gs_format == 20 { 8 } else { 16 });
    put_u16(&mut output, 0x2e, if gs_format == 20 { 2 } else { 16 });
    put_u16(&mut output, 0x30, 1);
    put_u16(&mut output, 0x32, if gs_format == 0 { 19 } else { 0 });
    put_u16(&mut output, 0x34, image_type);
    put_u16(&mut output, 0x36, if gs_format == 0 { 0 } else { 3 });
    put_u32(&mut output, 0x3c, 3 | if swizzled { 4 } else { 0 });
    output.append(&mut bitmap);
    output.extend_from_slice(&palette);
    validate_imgd(&output)?;
    Ok(output)
}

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

fn dimension_power(value: u32) -> u16 {
    let mut power = 1_u16;
    while value > (1_u32 << power) {
        power += 1;
    }
    power
}

fn swizzle_indexed8(data: Vec<u8>, width: usize, height: usize) -> Result<Vec<u8>, ImageError> {
    if !width.is_multiple_of(128) || !height.is_multiple_of(64) {
        return Err(ImageError::InvalidSwizzleDimensions);
    }
    Ok(page32_to_linear(
        &indexed8_to_pages(&data, width, height),
        width / 128,
        height / 64,
    ))
}

fn swizzle_indexed4(data: Vec<u8>, width: usize, height: usize) -> Result<Vec<u8>, ImageError> {
    if !width.is_multiple_of(128) || !height.is_multiple_of(128) {
        return Err(ImageError::InvalidSwizzleDimensions);
    }
    Ok(page32_to_linear(
        &indexed4_to_pages(&data, width, height),
        width / 128,
        height / 128,
    ))
}

const BLOCK_ORDER: [usize; 32] = [
    0, 1, 4, 5, 16, 17, 20, 21, 2, 3, 6, 7, 18, 19, 22, 23, 8, 9, 12, 13, 24, 25, 28, 29, 10, 11,
    14, 15, 26, 27, 30, 31,
];
const WORD_ORDER: [usize; 16] = [0, 1, 4, 5, 8, 9, 12, 13, 2, 3, 6, 7, 10, 11, 14, 15];
const COLUMN8_EVEN: [usize; 64] = [
    0, 4, 16, 20, 32, 36, 48, 52, 2, 6, 18, 22, 34, 38, 50, 54, 8, 12, 24, 28, 40, 44, 56, 60, 10,
    14, 26, 30, 42, 46, 58, 62, 33, 37, 49, 53, 1, 5, 17, 21, 35, 39, 51, 55, 3, 7, 19, 23, 41, 45,
    57, 61, 9, 13, 25, 29, 43, 47, 59, 63, 11, 15, 27, 31,
];
const COLUMN8_ODD: [usize; 64] = [
    32, 36, 48, 52, 0, 4, 16, 20, 34, 38, 50, 54, 2, 6, 18, 22, 40, 44, 56, 60, 8, 12, 24, 28, 42,
    46, 58, 62, 10, 14, 26, 30, 1, 5, 17, 21, 33, 37, 49, 53, 3, 7, 19, 23, 35, 39, 51, 55, 9, 13,
    25, 29, 41, 45, 57, 61, 11, 15, 27, 31, 43, 47, 59, 63,
];
const BLOCK_ORDER4: [usize; 32] = [
    0, 2, 8, 10, 1, 3, 9, 11, 4, 6, 12, 14, 5, 7, 13, 15, 16, 18, 24, 26, 17, 19, 25, 27, 20, 22,
    28, 30, 21, 23, 29, 31,
];
const COLUMN4_EVEN: [usize; 128] = [
    0x000, 0x020, 0x080, 0x0a0, 0x100, 0x120, 0x180, 0x1a0, 0x008, 0x028, 0x088, 0x0a8, 0x108,
    0x128, 0x188, 0x1a8, 0x010, 0x030, 0x090, 0x0b0, 0x110, 0x130, 0x190, 0x1b0, 0x018, 0x038,
    0x098, 0x0b8, 0x118, 0x138, 0x198, 0x1b8, 0x040, 0x060, 0x0c0, 0x0e0, 0x140, 0x160, 0x1c0,
    0x1e0, 0x048, 0x068, 0x0c8, 0x0e8, 0x148, 0x168, 0x1c8, 0x1e8, 0x050, 0x070, 0x0d0, 0x0f0,
    0x150, 0x170, 0x1d0, 0x1f0, 0x058, 0x078, 0x0d8, 0x0f8, 0x158, 0x178, 0x1d8, 0x1f8, 0x104,
    0x124, 0x184, 0x1a4, 0x004, 0x024, 0x084, 0x0a4, 0x10c, 0x12c, 0x18c, 0x1ac, 0x00c, 0x02c,
    0x08c, 0x0ac, 0x114, 0x134, 0x194, 0x1b4, 0x014, 0x034, 0x094, 0x0b4, 0x11c, 0x13c, 0x19c,
    0x1bc, 0x01c, 0x03c, 0x09c, 0x0bc, 0x144, 0x164, 0x1c4, 0x1e4, 0x044, 0x064, 0x0c4, 0x0e4,
    0x14c, 0x16c, 0x1cc, 0x1ec, 0x04c, 0x06c, 0x0cc, 0x0ec, 0x154, 0x174, 0x1d4, 0x1f4, 0x054,
    0x074, 0x0d4, 0x0f4, 0x15c, 0x17c, 0x1dc, 0x1fc, 0x05c, 0x07c, 0x0dc, 0x0fc,
];
const COLUMN4_ODD: [usize; 128] = [
    0x100, 0x120, 0x180, 0x1a0, 0x000, 0x020, 0x080, 0x0a0, 0x108, 0x128, 0x188, 0x1a8, 0x008,
    0x028, 0x088, 0x0a8, 0x110, 0x130, 0x190, 0x1b0, 0x010, 0x030, 0x090, 0x0b0, 0x118, 0x138,
    0x198, 0x1b8, 0x018, 0x038, 0x098, 0x0b8, 0x140, 0x160, 0x1c0, 0x1e0, 0x040, 0x060, 0x0c0,
    0x0e0, 0x148, 0x168, 0x1c8, 0x1e8, 0x048, 0x068, 0x0c8, 0x0e8, 0x150, 0x170, 0x1d0, 0x1f0,
    0x050, 0x070, 0x0d0, 0x0f0, 0x158, 0x178, 0x1d8, 0x1f8, 0x058, 0x078, 0x0d8, 0x0f8, 0x004,
    0x024, 0x084, 0x0a4, 0x104, 0x124, 0x184, 0x1a4, 0x00c, 0x02c, 0x08c, 0x0ac, 0x10c, 0x12c,
    0x18c, 0x1ac, 0x014, 0x034, 0x094, 0x0b4, 0x114, 0x134, 0x194, 0x1b4, 0x01c, 0x03c, 0x09c,
    0x0bc, 0x11c, 0x13c, 0x19c, 0x1bc, 0x044, 0x064, 0x0c4, 0x0e4, 0x144, 0x164, 0x1c4, 0x1e4,
    0x04c, 0x06c, 0x0cc, 0x0ec, 0x14c, 0x16c, 0x1cc, 0x1ec, 0x054, 0x074, 0x0d4, 0x0f4, 0x154,
    0x174, 0x1d4, 0x1f4, 0x05c, 0x07c, 0x0dc, 0x0fc, 0x15c, 0x17c, 0x1dc, 0x1fc,
];

fn indexed8_to_pages(data: &[u8], width: usize, height: usize) -> Vec<u8> {
    let pages_wide = width / 128;
    let mut output = vec![0; data.len()];
    for page_y in 0..height / 64 {
        for page_x in 0..pages_wide {
            let page_base = 0x2000 * (page_x + pages_wide * page_y);
            for block_y in 0..4 {
                for block_x in 0..8 {
                    let block = 0x100 * BLOCK_ORDER[block_x + block_y * 8];
                    for strip in 0..4 {
                        let column = if strip % 2 == 0 {
                            &COLUMN8_EVEN
                        } else {
                            &COLUMN8_ODD
                        };
                        for (sample, &offset) in column.iter().enumerate() {
                            let x = page_x * 128 + block_x * 16 + sample % 16;
                            let y = page_y * 64 + block_y * 16 + strip * 4 + sample / 16;
                            output[page_base + block + strip * 64 + offset] = data[x + width * y];
                        }
                    }
                }
            }
        }
    }
    output
}

fn indexed4_to_pages(data: &[u8], width: usize, height: usize) -> Vec<u8> {
    let pages_wide = width / 128;
    let mut output = vec![0_u8; data.len()];
    for page_y in 0..height / 128 {
        for page_x in 0..pages_wide {
            let page_base = 0x2000 * (page_x + pages_wide * page_y);
            for block_y in 0..8 {
                for block_x in 0..4 {
                    let block = 0x100 * BLOCK_ORDER4[block_x + block_y * 4];
                    for strip in 0..4 {
                        let column = if strip % 2 == 0 {
                            &COLUMN4_EVEN
                        } else {
                            &COLUMN4_ODD
                        };
                        for (sample, &bit_address) in column.iter().enumerate() {
                            let x = page_x * 128 + block_x * 32 + sample % 32;
                            let y = page_y * 128 + block_y * 16 + strip * 4 + sample / 32;
                            let logical = x + width * y;
                            let value = if logical.is_multiple_of(2) {
                                data[logical / 2] >> 4
                            } else {
                                data[logical / 2] & 0x0f
                            };
                            let byte =
                                &mut output[page_base + block + strip * 64 + bit_address / 8];
                            if bit_address.is_multiple_of(8) {
                                *byte = (*byte & 0xf0) | value;
                            } else {
                                *byte = (*byte & 0x0f) | (value << 4);
                            }
                        }
                    }
                }
            }
        }
    }
    output
}

fn page32_to_linear(data: &[u8], pages_wide: usize, pages_high: usize) -> Vec<u8> {
    let width = pages_wide * 64;
    let mut output = vec![0; data.len()];
    for page_y in 0..pages_high {
        for page_x in 0..pages_wide {
            let page_base = 0x2000 * (page_x + pages_wide * page_y);
            for block_y in 0..4 {
                for block_x in 0..8 {
                    let block = 0x100 * BLOCK_ORDER[block_x + block_y * 8];
                    for strip in 0..4 {
                        for (sample, &word) in WORD_ORDER.iter().enumerate() {
                            let x = page_x * 64 + block_x * 8 + sample % 8;
                            let y = page_y * 32 + block_y * 8 + strip * 2 + sample / 8;
                            let source = page_base + block + strip * 64 + word * 4;
                            let destination = (x + width * y) * 4;
                            output[destination..destination + 4]
                                .copy_from_slice(&data[source..source + 4]);
                        }
                    }
                }
            }
        }
    }
    output
}

fn read_u16(bytes: &[u8], offset: usize) -> Result<u16, ImageError> {
    let value = bytes
        .get(offset..offset + 2)
        .ok_or_else(|| ImageError::InvalidImgd("truncated header".into()))?;
    Ok(u16::from_le_bytes([value[0], value[1]]))
}

fn read_u32(bytes: &[u8], offset: usize) -> Result<u32, ImageError> {
    let value = bytes
        .get(offset..offset + 4)
        .ok_or_else(|| ImageError::InvalidImgd("truncated header".into()))?;
    Ok(u32::from_le_bytes([value[0], value[1], value[2], value[3]]))
}

fn put_u16(bytes: &mut [u8], offset: usize, value: u16) {
    bytes[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
}

fn put_u32(bytes: &mut [u8], offset: usize, value: u32) {
    bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;
    use png::Encoder;

    fn rgba_png() -> Vec<u8> {
        let mut output = Vec::new();
        {
            let mut encoder = Encoder::new(&mut output, 1, 1);
            encoder.set_color(ColorType::Rgba);
            encoder.set_depth(BitDepth::Eight);
            let mut writer = encoder.write_header().unwrap();
            writer.write_image_data(&[1, 2, 3, 255]).unwrap();
        }
        output
    }

    fn indexed4_png() -> Vec<u8> {
        let mut output = Vec::new();
        {
            let mut encoder = Encoder::new(&mut output, 2, 1);
            encoder.set_color(ColorType::Indexed);
            encoder.set_depth(BitDepth::Four);
            encoder.set_palette(vec![10, 20, 30, 40, 50, 60, 70, 80, 90]);
            encoder.set_trns(vec![255, 127]);
            let mut writer = encoder.write_header().unwrap();
            writer.write_image_data(&[0x12]).unwrap();
        }
        output
    }

    #[test]
    fn converts_rgba_png_to_canonical_imgd() {
        let image = compile_imgd(&rgba_png(), false).unwrap();
        validate_imgd(&image).unwrap();
        assert_eq!(read_u16(&image, 0x1c).unwrap(), 1);
        assert_eq!(read_u16(&image, 0x1e).unwrap(), 1);
        assert_eq!(read_u16(&image, 0x26).unwrap(), 0);
        assert_eq!(&image[HEADER_SIZE..], &[1, 2, 3, 255]);
    }

    #[test]
    fn preserves_valid_imgd_sources() {
        let image = compile_imgd(&rgba_png(), false).unwrap();
        assert_eq!(compile_imgd(&image, true).unwrap(), image);
    }

    #[test]
    fn converts_indexed4_pixels_palette_and_alpha() {
        let image = compile_imgd(&indexed4_png(), false).unwrap();
        validate_imgd(&image).unwrap();
        assert_eq!(read_u16(&image, 0x26).unwrap(), 20);
        assert_eq!(image[HEADER_SIZE], 0x21);
        let palette = HEADER_SIZE + 1;
        assert_eq!(&image[palette..palette + 4], &[10, 20, 30, 128]);
        assert_eq!(&image[palette + 4..palette + 8], &[40, 50, 60, 64]);
        assert_eq!(&image[palette + 12..palette + 16], &[0, 0, 0, 128]);
    }

    #[test]
    fn rejects_truncated_imgd_sources() {
        let mut image = compile_imgd(&rgba_png(), false).unwrap();
        image.pop();
        assert!(matches!(
            validate_imgd(&image),
            Err(ImageError::InvalidImgd(_))
        ));
    }

    #[test]
    fn fac_aligns_every_image() {
        let image = compile_imgd(&rgba_png(), false).unwrap();
        let fac = compile_fac(&[image.clone(), image]).unwrap();
        assert_eq!(fac.len(), FAC_ALIGNMENT * 2);
        assert_eq!(&fac[..4], IMGD_MAGIC);
        assert_eq!(&fac[FAC_ALIGNMENT..FAC_ALIGNMENT + 4], IMGD_MAGIC);
    }

    #[test]
    fn indexed_swizzle_requires_page_aligned_dimensions() {
        let image = Image {
            width: 8,
            height: 8,
            pixels: Pixels::Indexed8 {
                data: vec![0; 64],
                palette: vec![0; 1024],
            },
        };
        assert!(matches!(
            encode_imgd(image, true),
            Err(ImageError::InvalidSwizzleDimensions)
        ));
    }

    #[test]
    fn page_aligned_indexed_images_are_swizzled_without_resizing() {
        let image = Image {
            width: 128,
            height: 64,
            pixels: Pixels::Indexed8 {
                data: (0..8192).map(|value| value as u8).collect(),
                palette: vec![255; 1024],
            },
        };
        let encoded = encode_imgd(image, true).unwrap();
        validate_imgd(&encoded).unwrap();
        assert_eq!(read_u32(&encoded, 12).unwrap(), 8192);
        assert_eq!(read_u32(&encoded, 0x3c).unwrap(), 7);
    }

    fn synthetic_imgz(images: &[Vec<u8>]) -> Vec<u8> {
        write_imgz(
            &images.iter().map(Vec::as_slice).collect::<Vec<_>>(),
            &|| false,
        )
        .unwrap()
    }

    #[test]
    fn imgz_replaces_preserves_and_appends_images() {
        let first = compile_imgd(&rgba_png(), false).unwrap();
        let mut second = first.clone();
        second[HEADER_SIZE] = 9;
        let mut replacement = first.clone();
        replacement[HEADER_SIZE + 1] = 8;
        let original = synthetic_imgz(&[first.clone(), second.clone()]);

        let patched = patch_imgz(
            &original,
            &[(0, replacement.clone()), (2, first.clone())],
            &|| false,
        )
        .unwrap();
        let images = read_imgz_images(&patched, &|| false).unwrap();
        assert_eq!(
            images,
            vec![replacement.as_slice(), second.as_slice(), first.as_slice()]
        );
        assert_eq!(read_u32(&patched, 8).unwrap(), IMGZ_HEADER_SIZE as u32);
        assert_eq!(read_u32(&patched, 16).unwrap() as usize % 0x10, 0);
    }

    #[test]
    fn imgz_rejects_sparse_duplicate_and_overlapping_entries() {
        let image = compile_imgd(&rgba_png(), false).unwrap();
        let original = synthetic_imgz(std::slice::from_ref(&image));
        assert!(matches!(
            patch_imgz(&original, &[(2, image.clone())], &|| false),
            Err(ImageError::InvalidImgz(_))
        ));
        assert!(matches!(
            patch_imgz(
                &original,
                &[(0, image.clone()), (0, image.clone())],
                &|| false
            ),
            Err(ImageError::InvalidImgz(_))
        ));

        let mut overlapping = synthetic_imgz(&[image.clone(), image]);
        let first_offset = read_u32(&overlapping, 16).unwrap();
        put_u32(&mut overlapping, 24, first_offset + 1);
        assert!(matches!(
            read_imgz_images(&overlapping, &|| false),
            Err(ImageError::InvalidImgz(_))
        ));
    }

    #[test]
    fn imgz_patching_is_cancelable() {
        let image = compile_imgd(&rgba_png(), false).unwrap();
        let original = synthetic_imgz(std::slice::from_ref(&image));
        assert!(matches!(
            patch_imgz(&original, &[(0, image)], &|| true),
            Err(ImageError::Cancelled)
        ));
    }
}
