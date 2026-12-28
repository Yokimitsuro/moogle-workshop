//! Puts the pixels in the order that the PS2 memory has.
//!
//! The memory has pages, each page has blocks, and each block has four strips.

use crate::error::ImageError;

pub(crate) fn swizzle_indexed8(
    data: Vec<u8>,
    width: usize,
    height: usize,
) -> Result<Vec<u8>, ImageError> {
    if !width.is_multiple_of(128) || !height.is_multiple_of(64) {
        return Err(ImageError::InvalidSwizzleDimensions);
    }
    Ok(page32_to_linear(
        &indexed8_to_pages(&data, width, height),
        width / 128,
        height / 64,
    ))
}

pub(crate) fn swizzle_indexed4(
    data: Vec<u8>,
    width: usize,
    height: usize,
) -> Result<Vec<u8>, ImageError> {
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
