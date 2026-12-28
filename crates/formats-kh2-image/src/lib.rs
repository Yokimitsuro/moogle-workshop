//! Makes the images of KH2 from PNG files.

mod bytes;
mod decode;
mod error;
mod fac;
mod imgd;
mod imgz;
mod swizzle;
#[cfg(test)]
mod tests;

pub use error::ImageError;
pub use fac::compile_fac;
pub use imgd::validate_imgd;
pub use imgz::{MAX_IMGZ_BYTES, MAX_IMGZ_IMAGES, patch_imgz};

pub const MAX_SOURCE_BYTES: usize = 64 * 1024 * 1024;
const PNG_SIGNATURE: &[u8; 8] = b"\x89PNG\r\n\x1a\n";

/// Converts a PNG. An image of the game is only checked.
///
/// `swizzled` puts the pixels in the order of the PS2 memory, as some files need.
pub fn compile_imgd(source: &[u8], swizzled: bool) -> Result<Vec<u8>, ImageError> {
    if source.starts_with(PNG_SIGNATURE) {
        return imgd::encode(decode::decode_png(source)?, swizzled);
    }
    if source.starts_with(imgd::MAGIC) {
        validate_imgd(source)?;
        return Ok(source.to_vec());
    }
    Err(ImageError::UnknownFormat)
}
