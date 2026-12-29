//! The icon and the pictures of a repository.

use base64::{Engine, engine::general_purpose::STANDARD};
use moogle_mod_package::{MAX_ICON_BYTES, image_mime};
use std::path::Path;

use crate::files::read_repository_file;

const MAX_PREVIEWS: usize = 3;
const PREVIEWS: [&str; 4] = ["preview", "preview-1", "preview-2", "preview-3"];

/// The size limits of a picture.
#[derive(Clone, Copy)]
struct Limits {
    bytes: u64,
    pixels: usize,
}

const ICON: Limits = Limits {
    bytes: MAX_ICON_BYTES,
    pixels: 2_000_000,
};
const PREVIEW: Limits = Limits {
    bytes: 2 * 1024 * 1024,
    pixels: 8_000_000,
};

pub(super) struct RepositoryMedia {
    /// Name inside the package and contents.
    pub files: Vec<(String, Vec<u8>)>,
    pub declared_logo_loaded: bool,
}

/// The icon and the previews as they are shown before importing, and whether the
/// declared logo could be used.
pub(super) fn review_artwork(
    root: &Path,
    declared_logo: Option<&str>,
) -> (Option<String>, Vec<String>, bool) {
    let mut icon = None;
    let mut previews = Vec::new();
    let media = read_media(root, declared_logo);
    for (name, bytes) in media.files {
        let is_icon = name.starts_with("media/icon.");
        let limits = if is_icon { ICON } else { PREVIEW };
        if let Some(mime) = image_mime(&bytes, limits.pixels) {
            let source = format!("data:{mime};base64,{}", STANDARD.encode(bytes));
            if is_icon {
                icon = Some(source);
            } else {
                previews.push(source);
            }
        }
    }
    (icon, previews, media.declared_logo_loaded)
}

/// The declared logo or the usual icon file, and up to three previews.
pub(super) fn read_media(root: &Path, declared_logo: Option<&str>) -> RepositoryMedia {
    let logo = declared_logo.and_then(|path| Some((path, read_raster(root, path, ICON)?)));
    let declared_logo_loaded = logo.is_some();
    let used = logo.as_ref().map_or("", |(path, _)| *path);
    let mut files = Vec::new();
    files.extend(match &logo {
        Some((_, (extension, bytes))) => Some((format!("media/icon.{extension}"), bytes.clone())),
        None => find_raster(root, "icon", used, ICON),
    });
    files.extend(
        PREVIEWS
            .into_iter()
            .filter_map(|name| find_raster(root, name, used, PREVIEW))
            .take(MAX_PREVIEWS),
    );
    RepositoryMedia {
        files,
        declared_logo_loaded,
    }
}

/// Every file that can be the icon or a preview without being named.
pub(super) fn usual_pictures() -> impl Iterator<Item = String> {
    std::iter::once("icon")
        .chain(PREVIEWS)
        .flat_map(usual_places)
}

fn usual_places(name: &str) -> impl Iterator<Item = String> {
    ["", "media/"].into_iter().flat_map(move |folder| {
        ["png", "jpg", "jpeg", "webp"].map(|extension| format!("{folder}{name}.{extension}"))
    })
}

/// Looks for a picture in the usual places, except in the file `used`.
fn find_raster(root: &Path, name: &str, used: &str, limits: Limits) -> Option<(String, Vec<u8>)> {
    usual_places(name)
        .filter(|path| !path.eq_ignore_ascii_case(used))
        .find_map(|path| read_raster(root, &path, limits))
        .map(|(extension, bytes)| (format!("media/{name}.{extension}"), bytes))
}

/// The contents of a picture and the extension for its real format.
fn read_raster(root: &Path, path: &str, limits: Limits) -> Option<(&'static str, Vec<u8>)> {
    let bytes = read_repository_file(root, path, limits.bytes).ok()?;
    let extension = match image_mime(&bytes, limits.pixels)? {
        "image/png" => "png",
        "image/jpeg" => "jpg",
        _ => "webp",
    };
    Some((extension, bytes))
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn copies_optional_artwork_but_rejects_disguised_content_and_large_icons() {
        let directory = tempfile::tempdir().unwrap();
        let mut header = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        header.extend(1_u32.to_be_bytes());
        header.extend(1_u32.to_be_bytes());
        header.resize(64, 0);
        fs::write(directory.path().join("icon.png"), &header).unwrap();
        fs::write(directory.path().join("preview.png"), &header).unwrap();
        fs::write(directory.path().join("preview-1.jpg"), b"<svg/>").unwrap();
        let media = read_media(directory.path(), None).files;
        assert_eq!(
            media
                .iter()
                .map(|(name, _)| name.as_str())
                .collect::<Vec<_>>(),
            ["media/icon.png", "media/preview.png"]
        );
        // Real community icons can exceed the previous 512 KiB cap.
        let mut large_icon = header.clone();
        large_icon.resize(1_752_095, 0);
        fs::write(directory.path().join("icon.png"), large_icon).unwrap();
        assert_eq!(read_media(directory.path(), None).files.len(), 2);
        fs::write(
            directory.path().join("icon.png"),
            vec![0_u8; moogle_mod_package::MAX_ICON_BYTES as usize + 1],
        )
        .unwrap();
        assert_eq!(read_media(directory.path(), None).files.len(), 1);
    }

    #[test]
    fn review_keeps_icon_and_previews_separate_and_missing_art_is_optional() {
        let directory = tempfile::tempdir().unwrap();
        assert_eq!(
            review_artwork(directory.path(), None),
            (None, vec![], false)
        );
        let mut header = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        header.extend(1_u32.to_be_bytes());
        header.extend(1_u32.to_be_bytes());
        header.resize(64, 0);
        fs::write(directory.path().join("preview.png"), &header).unwrap();
        let (icon, previews, declared_logo_loaded) = review_artwork(directory.path(), None);
        assert!(icon.is_none()); // Never reuse the preview in the icon slot.
        assert_eq!(previews.len(), 1);
        assert!(!declared_logo_loaded);
        assert_eq!(
            previews[0],
            format!("data:image/png;base64,{}", STANDARD.encode(&header))
        );
        fs::write(directory.path().join("icon.png"), &header).unwrap();
        let (icon, previews, _) = review_artwork(directory.path(), None);
        assert!(icon.is_some());
        assert_eq!(previews.len(), 1);
        fs::write(directory.path().join("icon.png"), b"<svg><script/></svg>").unwrap();
        assert!(review_artwork(directory.path(), None).0.is_none());
    }

    #[test]
    fn declared_logo_has_priority_is_canonicalized_and_is_not_duplicated() {
        let directory = tempfile::tempdir().unwrap();
        fs::create_dir(directory.path().join("artwork")).unwrap();
        let mut declared = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        declared.extend(1_u32.to_be_bytes());
        declared.extend(1_u32.to_be_bytes());
        declared.resize(64, 1);
        let mut conventional = declared.clone();
        conventional[63] = 2;
        fs::write(directory.path().join("artwork/custom.brand"), &declared).unwrap();
        fs::write(directory.path().join("icon.png"), conventional).unwrap();
        fs::write(directory.path().join("preview.png"), &declared).unwrap();

        let media = read_media(directory.path(), Some("artwork/custom.brand"));
        assert!(media.declared_logo_loaded);
        assert_eq!(media.files[0], ("media/icon.png".to_owned(), declared));
        assert_eq!(media.files[1].0, "media/preview.png");

        let media = read_media(directory.path(), Some("preview.png"));
        assert!(media.declared_logo_loaded);
        assert_eq!(media.files.len(), 1);
        assert_eq!(media.files[0].0, "media/icon.png");
    }

    #[test]
    fn missing_declared_logo_falls_back_to_conventional_icon() {
        let directory = tempfile::tempdir().unwrap();
        let mut header = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        header.extend(1_u32.to_be_bytes());
        header.extend(1_u32.to_be_bytes());
        header.resize(64, 0);
        fs::write(directory.path().join("icon.png"), &header).unwrap();

        let media = read_media(directory.path(), Some("artwork/missing.png"));
        assert!(!media.declared_logo_loaded);
        assert_eq!(media.files, [("media/icon.png".to_owned(), header)]);
    }
}
