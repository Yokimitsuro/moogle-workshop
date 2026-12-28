//! Reads the PNG files of the mods.

use crate::MAX_SOURCE_BYTES;
use crate::error::ImageError;
use png::{BitDepth, ColorType, Decoder, Limits};
use std::io::Cursor;

/// The pixels of an image. The palettes have four bytes for each colour.
#[derive(Debug)]
pub(crate) enum Pixels {
    Indexed4 { data: Vec<u8>, palette: Vec<u8> },
    Indexed8 { data: Vec<u8>, palette: Vec<u8> },
    Rgba(Vec<u8>),
}

#[derive(Debug)]
pub(crate) struct Image {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) pixels: Pixels,
}

pub(crate) fn decode_png(source: &[u8]) -> Result<Image, ImageError> {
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
