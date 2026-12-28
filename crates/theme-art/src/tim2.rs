//! Decoder for the single-picture, 32-bit TIM2 files of the PC launchers.
use crate::ArtError;
use image::RgbaImage;

const FILE_HEADER: usize = 16;
const PICTURE_HEADER: usize = 48;
const TRUE_COLOR_32: u8 = 3;
const MAX_SIDE: u32 = 4096;

pub fn decode(bytes: &[u8]) -> Result<RgbaImage, ArtError> {
    let header = bytes
        .get(FILE_HEADER..FILE_HEADER + PICTURE_HEADER)
        .filter(|_| bytes.starts_with(b"TIM2"))
        .ok_or(ArtError::Invalid("not a TIM2 picture"))?;
    let half = |at: usize| usize::from(u16::from_le_bytes([header[at], header[at + 1]]));
    let (width, height) = (half(20) as u32, half(22) as u32);
    if header[19] != TRUE_COLOR_32 {
        return Err(ArtError::Invalid("unsupported TIM2 color format"));
    }
    if width == 0 || height == 0 || width > MAX_SIDE || height > MAX_SIDE {
        return Err(ArtError::Invalid("TIM2 dimensions"));
    }
    let start = FILE_HEADER + half(12);
    let size = width as usize * height as usize * 4;
    let pixels = bytes
        .get(start..start + size)
        .ok_or(ArtError::Invalid("truncated TIM2 picture"))?;
    RgbaImage::from_raw(width, height, pixels.to_vec())
        .ok_or(ArtError::Invalid("TIM2 picture size"))
}
