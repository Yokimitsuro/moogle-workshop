use moogle_domain::{
    ArchiveEntryAction, ArchiveEntryRecipe, ArchiveEntrySelector, ArchiveFormat, ArchiveRecipe,
    ContentRef, Digest, ModId, VirtualPath,
};
use sha2::{Digest as _, Sha256};
use std::fs;

use super::content::OwnedProvider;
use super::fixture::put;
use crate::archive::rebuild::ArchiveBuildContext;
use crate::archive::{rebuild_archive_recipe_file, validate_archive_recipe};
use crate::error::Error;
use crate::games::{KH1_GAME, KH2_GAME};

fn synthetic_imgd(pixel: [u8; 4]) -> Vec<u8> {
    let mut image = vec![0_u8; 0x40 + pixel.len()];
    image[..4].copy_from_slice(b"IMGD");
    put(&mut image, 4, 0x100);
    put(&mut image, 8, 0x40);
    put(&mut image, 12, pixel.len() as u32);
    put(&mut image, 16, 0x44);
    image[0x1c..0x1e].copy_from_slice(&1_u16.to_le_bytes());
    image[0x1e..0x20].copy_from_slice(&1_u16.to_le_bytes());
    image[0x40..].copy_from_slice(&pixel);
    moogle_formats_kh2_image::validate_imgd(&image).unwrap();
    image
}

fn synthetic_imgz(images: &[Vec<u8>]) -> Vec<u8> {
    let directory_end = 0x10 + images.len() * 8;
    let data_start = directory_end.next_multiple_of(0x10);
    let mut output = vec![0_u8; data_start];
    output[..4].copy_from_slice(b"IMGZ");
    put(&mut output, 4, 0x100);
    put(&mut output, 8, 0x10);
    put(&mut output, 12, images.len() as u32);
    for (index, image) in images.iter().enumerate() {
        let offset = output.len();
        put(&mut output, 0x10 + index * 8, offset as u32);
        put(&mut output, 0x14 + index * 8, image.len() as u32);
        output.extend_from_slice(image);
    }
    output
}

#[test]
fn imgz_recipe_replaces_an_index_and_preserves_other_images() {
    let temporary = tempfile::tempdir().unwrap();
    let first = synthetic_imgd([1, 2, 3, 255]);
    let second = synthetic_imgd([4, 5, 6, 255]);
    let replacement = synthetic_imgd([7, 8, 9, 255]);
    let input_path = temporary.path().join("input.imgz");
    fs::write(&input_path, synthetic_imgz(&[first.clone(), second])).unwrap();
    let source = ContentRef {
        package: ModId::new("example.imgz").unwrap(),
        path: VirtualPath::new("content/replacement.imd").unwrap(),
        size: replacement.len() as u64,
        digest: Digest::new(Sha256::digest(&replacement).into()),
    };
    let recipe = ArchiveRecipe {
        format: ArchiveFormat::Imgz,
        entries: vec![ArchiveEntryRecipe {
            selector: ArchiveEntrySelector::Position(1),
            action: ArchiveEntryAction::Replace(source),
        }],
    };
    let context = ArchiveBuildContext {
        installation: None,
        content: &OwnedProvider(replacement.clone()),
        temporary: temporary.path(),
    };
    let output_path =
        rebuild_archive_recipe_file(&context, &input_path, &recipe, &mut 0, &mut |_| true).unwrap();
    let output = fs::read(output_path).unwrap();
    assert_eq!(u32::from_le_bytes(output[12..16].try_into().unwrap()), 2);
    let first_offset = u32::from_le_bytes(output[16..20].try_into().unwrap()) as usize;
    let first_size = u32::from_le_bytes(output[20..24].try_into().unwrap()) as usize;
    let second_offset = u32::from_le_bytes(output[24..28].try_into().unwrap()) as usize;
    let second_size = u32::from_le_bytes(output[28..32].try_into().unwrap()) as usize;
    assert_eq!(&output[first_offset..first_offset + first_size], first);
    assert_eq!(
        &output[second_offset..second_offset + second_size],
        replacement
    );
}

#[test]
fn imgz_recipe_is_kh2_only_and_cancellation_leaves_no_output() {
    let temporary = tempfile::tempdir().unwrap();
    let image = synthetic_imgd([1, 2, 3, 255]);
    let input_path = temporary.path().join("input.imgz");
    fs::write(&input_path, synthetic_imgz(std::slice::from_ref(&image))).unwrap();
    let source = ContentRef {
        package: ModId::new("example.imgz-cancel").unwrap(),
        path: VirtualPath::new("content/replacement.imd").unwrap(),
        size: image.len() as u64,
        digest: Digest::new(Sha256::digest(&image).into()),
    };
    let recipe = ArchiveRecipe {
        format: ArchiveFormat::Imgz,
        entries: vec![ArchiveEntryRecipe {
            selector: ArchiveEntrySelector::Position(0),
            action: ArchiveEntryAction::Replace(source),
        }],
    };
    assert!(validate_archive_recipe(&recipe, "image/example.imz", KH2_GAME).is_ok());
    assert!(validate_archive_recipe(&recipe, "image/example.imz", KH1_GAME).is_err());

    let context = ArchiveBuildContext {
        installation: None,
        content: &OwnedProvider(image),
        temporary: temporary.path(),
    };
    assert!(matches!(
        rebuild_archive_recipe_file(&context, &input_path, &recipe, &mut 0, &mut |_| false),
        Err(Error::Cancelled)
    ));
    assert_eq!(fs::read_dir(temporary.path()).unwrap().count(), 1);
}
