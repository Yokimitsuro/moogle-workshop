use super::*;
use crate::picture::{decode, encode, format};
use image::codecs::jpeg::JpegEncoder;
use image::{DynamicImage, ImageFormat};
use moogle_formats_pc_package::path_hash;
use std::fs;
use std::path::Path;

fn tim2_picture(width: u16, height: u16, color: [u8; 4]) -> Vec<u8> {
    let pixels = color.repeat(usize::from(width) * usize::from(height));
    let mut bytes = b"TIM2\x04\0\x01\0\0\0\0\0\0\0\0\0".to_vec();
    let mut header = [0_u8; 48];
    header[0..4].copy_from_slice(&(48 + pixels.len() as u32).to_le_bytes());
    header[8..12].copy_from_slice(&(pixels.len() as u32).to_le_bytes());
    header[12..14].copy_from_slice(&48_u16.to_le_bytes());
    header[17] = 1;
    header[19] = 3;
    header[20..22].copy_from_slice(&width.to_le_bytes());
    header[22..24].copy_from_slice(&height.to_le_bytes());
    bytes.extend(header);
    bytes.extend(pixels);
    bytes
}

/// One plaintext launcher entry, as the PC releases store these pictures.
fn write_launcher(folder: &Path, package: &str, path: &str, content: &[u8]) {
    fs::create_dir_all(folder).unwrap();
    let size = content.len() as u32;
    let mut pkg = Vec::new();
    pkg.extend(size.to_le_bytes());
    pkg.extend(0_u32.to_le_bytes());
    pkg.extend((-2_i32).to_le_bytes());
    pkg.extend(0_u32.to_le_bytes());
    pkg.extend(content);
    pkg.resize(pkg.len().next_multiple_of(16), 0);
    let mut hed = path_hash(path).to_vec();
    hed.extend(0_u64.to_le_bytes());
    hed.extend((pkg.len() as u32).to_le_bytes());
    hed.extend(size.to_le_bytes());
    fs::write(folder.join(format!("{package}.hed")), hed).unwrap();
    fs::write(folder.join(format!("{package}.pkg")), pkg).unwrap();
}

fn jpeg(width: u32, height: u32) -> Vec<u8> {
    encode(&DynamicImage::ImageRgb8(image::RgbImage::from_pixel(
        width,
        height,
        image::Rgb([20, 40, 200]),
    )))
    .unwrap()
}

/// A Steam library image large enough for every crop, without resizing it.
fn steam_hero(steam: &Path, app_id: u32) {
    let folder = steam.join(format!("appcache/librarycache/{app_id}"));
    fs::create_dir_all(&folder).unwrap();
    let mut bytes = Vec::new();
    JpegEncoder::new(&mut bytes)
        .encode_image(&image::RgbImage::from_pixel(
            1920,
            620,
            image::Rgb([200, 40, 20]),
        ))
        .unwrap();
    fs::write(folder.join("library_hero.jpg"), bytes).unwrap();
}

#[test]
fn catalog_uses_one_entry_per_theme_and_safe_addresses() {
    let mut themes = THEME_ART
        .iter()
        .map(|entry| entry.theme)
        .collect::<Vec<_>>();
    themes.sort_unstable();
    themes.dedup();
    assert_eq!(themes.len(), THEME_ART.len());
    for entry in THEME_ART {
        if let PublicSource::Address { url, sha256 } = entry.public.source {
            assert!(url.starts_with("https://"));
            assert!(sha256.is_none_or(|digest| digest.len() == 64));
            // Anyone can edit a wiki, so its pictures are only accepted unchanged.
            assert!(!url.contains("wiki") || sha256.is_some());
        }
    }
}

#[test]
fn prefers_the_installed_game_and_keeps_the_result() {
    let folder = tempfile::tempdir().unwrap();
    let cache = folder.path().join("cache");
    let game = folder.path().join("game");
    write_launcher(
        &game.join("Image"),
        "Mare",
        "bg/themes/en/thumbnail_L_kh1.tm2",
        &tim2_picture(1100, 640, [10, 200, 30, 255]),
    );
    let art = load("kh1", &cache, std::slice::from_ref(&game), &[]).unwrap();
    assert_eq!(art.mime, "image/jpeg");
    assert!(!art.replaceable);
    let picture = decode(&art.bytes).unwrap().to_rgb8();
    assert_eq!((picture.width(), picture.height()), (394, 592));
    assert!(picture.get_pixel(100, 100).0[1] > 180);

    fs::remove_dir_all(&game).unwrap();
    assert_eq!(cached("kh1", &cache).unwrap(), Some(art.clone()));
    assert_eq!(load("kh1", &cache, &[], &[]).unwrap(), art);
}

#[test]
fn finds_the_launcher_inside_a_language_folder() {
    let folder = tempfile::tempdir().unwrap();
    write_launcher(
        &folder.path().join("Image/en"),
        "Mare",
        "bg/themes/en/thumbnail_L_kh2.tm2",
        &tim2_picture(1100, 640, [1, 2, 3, 255]),
    );
    let cache = folder.path().join("cache");
    let art = load("kh2", &cache, &[folder.path().to_owned()], &[]).unwrap();
    assert!(!art.replaceable);
}

#[test]
fn replaces_a_public_picture_once_the_game_is_installed() {
    let folder = tempfile::tempdir().unwrap();
    let (cache, steam) = (folder.path().join("cache"), folder.path().join("steam"));
    steam_hero(&steam, 2_552_430);
    let public = load("days", &cache, &[], &[steam]).unwrap();
    assert!(public.replaceable);
    // Nothing better appeared: the stored picture is used and nothing is downloaded.
    assert_eq!(load("days", &cache, &[], &[]).unwrap(), public);

    let game = folder.path().join("game");
    write_launcher(
        &game.join("Image"),
        "Mare",
        "bg/themes/en/thumbnail_L_days.tm2",
        &tim2_picture(1100, 640, [250, 120, 0, 255]),
    );
    let better = load("days", &cache, &[game], &[]).unwrap();
    assert!(!better.replaceable);
    assert_eq!(cached("days", &cache).unwrap(), Some(better));
}

#[test]
fn a_damaged_launcher_falls_back_to_the_public_picture() {
    let folder = tempfile::tempdir().unwrap();
    let steam = folder.path().join("steam");
    steam_hero(&steam, 2_552_430);
    let game = folder.path().join("game");
    for content in [b"TIM2".to_vec(), tim2_picture(64, 64, [0; 4])] {
        write_launcher(
            &game.join("Image"),
            "Mare",
            "bg/themes/en/thumbnail_L_bbs.tm2",
            &content,
        );
        let cache = tempfile::tempdir().unwrap();
        let art = load(
            "bbs",
            cache.path(),
            std::slice::from_ref(&game),
            std::slice::from_ref(&steam),
        )
        .unwrap();
        assert!(art.replaceable);
    }
}

#[test]
fn rejects_unknown_themes_and_ignores_damaged_cache_files() {
    let folder = tempfile::tempdir().unwrap();
    assert!(cached("../kh1", folder.path()).is_err());
    fs::write(folder.path().join("kh1-launcher-v1.img"), b"<svg/>").unwrap();
    assert_eq!(cached("kh1", folder.path()).unwrap(), None);
}

#[test]
fn keeps_transparency_and_limits_the_size() {
    let mut picture = image::RgbaImage::from_pixel(1000, 2000, image::Rgba([9, 9, 9, 255]));
    picture.put_pixel(0, 0, image::Rgba([50, 60, 70, 0]));
    let transparent = decode(&encode(&picture.into()).unwrap()).unwrap();
    assert_eq!((transparent.width(), transparent.height()), (450, 900));
    assert!(transparent.color().has_alpha());
    assert_eq!(format(&jpeg(10, 10)), Some(ImageFormat::Jpeg));
}

#[test]
fn rejects_malformed_tim2_pictures() {
    let valid = tim2_picture(4, 4, [1, 2, 3, 255]);
    assert!(tim2::decode(&valid).is_ok());
    assert!(tim2::decode(&valid[..valid.len() - 1]).is_err());
    assert!(tim2::decode(&valid[..40]).is_err());
    let mut indexed = valid.clone();
    indexed[16 + 19] = 5;
    assert!(tim2::decode(&indexed).is_err());
    let mut huge = valid;
    huge[16 + 20..16 + 22].copy_from_slice(&u16::MAX.to_le_bytes());
    assert!(tim2::decode(&huge).is_err());
}
