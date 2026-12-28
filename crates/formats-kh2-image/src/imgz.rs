//! IMGZ: a list of images.

use crate::bytes::{put_u32, read_u32};
use crate::error::ImageError;
use crate::imgd::validate_imgd;
use std::collections::BTreeMap;
use std::ops::Range;

const MAGIC: &[u8; 4] = b"IMGZ";
const HEADER_SIZE: usize = 0x10;
pub const MAX_IMGZ_BYTES: usize = 512 * 1024 * 1024;
pub const MAX_IMGZ_IMAGES: usize = 65_536;

/// Replaces images by their position. The next position after the last one adds an image. The
/// rest stay as they were.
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
    let mut images = read_images(original, cancelled)?;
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
    write(&images, cancelled)
}

pub(crate) fn read_images<'a>(
    bytes: &'a [u8],
    cancelled: &dyn Fn() -> bool,
) -> Result<Vec<&'a [u8]>, ImageError> {
    let mut images = Vec::new();
    for range in read_directory(bytes, cancelled)? {
        check_cancelled(cancelled)?;
        let image = &bytes[range];
        validate_imgd(image).map_err(|error| {
            ImageError::InvalidImgz(format!("contained image is invalid: {error}"))
        })?;
        images.push(image);
    }
    Ok(images)
}

/// Where each image is.
fn read_directory(
    bytes: &[u8],
    cancelled: &dyn Fn() -> bool,
) -> Result<Vec<Range<usize>>, ImageError> {
    check_cancelled(cancelled)?;
    if bytes.len() < HEADER_SIZE || &bytes[..4] != MAGIC {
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
    if directory_offset < HEADER_SIZE || directory_end > bytes.len() {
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
        ranges.push(offset..end);
    }
    let mut ordered_ranges = ranges.clone();
    ordered_ranges.sort_unstable_by_key(|range| (range.start, range.end));
    if ordered_ranges
        .windows(2)
        .any(|pair| pair[0].end > pair[1].start)
    {
        return Err(ImageError::InvalidImgz("image ranges overlap".into()));
    }
    Ok(ranges)
}

pub(crate) fn write(images: &[&[u8]], cancelled: &dyn Fn() -> bool) -> Result<Vec<u8>, ImageError> {
    if images.len() > MAX_IMGZ_IMAGES {
        return Err(ImageError::TooLarge);
    }
    let directory_bytes = images.len().checked_mul(8).ok_or(ImageError::TooLarge)?;
    let after_directory = HEADER_SIZE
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
    output[..4].copy_from_slice(MAGIC);
    put_u32(&mut output, 4, 0x100);
    put_u32(&mut output, 8, HEADER_SIZE as u32);
    put_u32(&mut output, 12, count);
    let mut offset = base_offset;
    for (index, image) in images.iter().enumerate() {
        check_cancelled(cancelled)?;
        validate_imgd(image)?;
        let entry = HEADER_SIZE + index * 8;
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
