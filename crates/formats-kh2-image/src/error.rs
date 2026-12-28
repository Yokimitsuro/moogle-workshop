//! What can be wrong in an image.

use thiserror::Error;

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
