//! The icon and the pictures of a package.

use moogle_mod_package::{ModPackage, PackageLimits};
use tempfile::TempDir;

use crate::fixture::{CONTENT, digest, manifest, write_package};

#[test]
fn presentation_is_optional_and_media_never_becomes_patch_content() {
    let directory = TempDir::new().unwrap();
    let text = manifest(digest(CONTENT), CONTENT.len()).replace(
        "name = \"Synthetic package\"",
        "name = \"Synthetic package\"\ndescription = \"Author description\"",
    );
    let mut header = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
    header.extend(1_u32.to_be_bytes());
    header.extend(1_u32.to_be_bytes());
    header.resize(64, 0);
    let path = write_package(
        &directory,
        &text,
        &[
            ("content/example.bin", CONTENT),
            ("media/icon.png", &header),
            ("media/preview.png", &header),
            ("media/bad.jpg", b"<script>not an image</script>"),
        ],
    );
    let package = ModPackage::open(path, &PackageLimits::default()).unwrap();
    let basic = package.presentation(false).unwrap();
    assert_eq!(basic.description.as_deref(), Some("Author description"));
    assert!(basic.icon.is_some());
    assert!(basic.previews.is_empty());
    let full = package.presentation(true).unwrap();
    assert_eq!(full.previews.len(), 1);
    assert_eq!(package.manifest().variants[0].operations.len(), 1);
}

#[test]
fn icon_reader_accepts_bounded_large_artwork_without_substituting_previews() {
    let directory = TempDir::new().unwrap();
    let text = manifest(digest(CONTENT), CONTENT.len());
    let mut header = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
    header.extend(1024_u32.to_be_bytes());
    header.extend(1024_u32.to_be_bytes());
    let mut icon = header.clone();
    // Pseudorandom padding avoids turning this header-only fixture into a ZIP bomb.
    let mut seed = 0x12345678_u32;
    while icon.len() < 1_752_095 {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        icon.push(seed as u8);
    }
    let path = write_package(
        &directory,
        &text,
        &[
            ("content/example.bin", CONTENT),
            ("media/icon.png", &icon),
            ("media/preview.png", &header),
        ],
    );
    let package = ModPackage::open(&path, &PackageLimits::default()).unwrap();
    assert_eq!(
        package.presentation(false).unwrap().icon.unwrap().name,
        "media/icon.png"
    );
    let path = write_package(
        &directory,
        &text,
        &[
            ("content/example.bin", CONTENT),
            ("media/preview.png", &header),
        ],
    );
    let package = ModPackage::open(&path, &PackageLimits::default()).unwrap();
    let basic = package.presentation(false).unwrap();
    assert!(basic.icon.is_none());
    assert!(basic.previews.is_empty());
    let full = package.presentation(true).unwrap();
    assert!(full.icon.is_none());
    assert_eq!(full.previews.len(), 1);
}
