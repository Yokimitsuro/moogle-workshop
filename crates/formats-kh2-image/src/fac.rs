//! FAC: several images, one after another.

use crate::error::ImageError;
use crate::imgd::validate_imgd;

const ALIGNMENT: usize = 0x800;
const MAX_BYTES: usize = 512 * 1024 * 1024;

/// Joins the images. Each one starts at a multiple of 0x800.
pub fn compile_fac(images: &[Vec<u8>]) -> Result<Vec<u8>, ImageError> {
    if images.is_empty() {
        return Err(ImageError::InvalidImgd(
            "a FAC must contain at least one image".into(),
        ));
    }
    let mut output = Vec::new();
    for image in images {
        validate_imgd(image)?;
        let length = output.len().checked_add(image.len());
        let length = length.and_then(|length| length.checked_next_multiple_of(ALIGNMENT));
        let length = length.filter(|length| *length <= MAX_BYTES);
        output.extend_from_slice(image);
        output.resize(length.ok_or(ImageError::TooLarge)?, 0);
    }
    Ok(output)
}
