use super::*;
use crate::bytes::{put_u32, read_u16, read_u32};
use crate::decode::{Image, Pixels};
use crate::imgd::HEADER_SIZE;
use png::{BitDepth, ColorType, Encoder};

/// The images of a FAC start at a multiple of this.
const FAC_IMAGE: usize = 0x800;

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
    assert_eq!(fac.len(), FAC_IMAGE * 2);
    assert_eq!(&fac[..4], b"IMGD");
    assert_eq!(&fac[FAC_IMAGE..FAC_IMAGE + 4], b"IMGD");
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
        imgd::encode(image, true),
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
    let encoded = imgd::encode(image, true).unwrap();
    validate_imgd(&encoded).unwrap();
    assert_eq!(read_u32(&encoded, 12).unwrap(), 8192);
    assert_eq!(read_u32(&encoded, 0x3c).unwrap(), 7);
}

fn synthetic_imgz(images: &[Vec<u8>]) -> Vec<u8> {
    imgz::write(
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
    let images = imgz::read_images(&patched, &|| false).unwrap();
    assert_eq!(
        images,
        vec![replacement.as_slice(), second.as_slice(), first.as_slice()]
    );
    assert_eq!(read_u32(&patched, 8).unwrap(), 0x10);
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
        imgz::read_images(&overlapping, &|| false),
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
