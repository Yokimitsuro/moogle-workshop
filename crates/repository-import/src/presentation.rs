//! Optional local repository artwork, copied as media rather than patch operations.
use base64::{Engine, engine::general_purpose::STANDARD};
use std::fs::{self, File};
use std::io::Read;
use std::path::Path;

pub(super) struct RepositoryMedia {
    pub files: Vec<(String, Vec<u8>)>,
    pub declared_logo_loaded: bool,
}

/// The review uses exactly the same optional raster files as the imported package.
/// No remote URL is loaded and a preview is never substituted for a missing icon.
pub(super) fn review_artwork(
    root: &Path,
    declared_logo: Option<&str>,
) -> (Option<String>, Vec<String>, bool) {
    let mut icon = None;
    let mut previews = Vec::new();
    let media = read_media(root, declared_logo);
    for (name, bytes) in media.files {
        let is_icon = name.starts_with("media/icon.");
        if let Some(mime) =
            moogle_mod_package::image_mime(&bytes, if is_icon { 2_000_000 } else { 8_000_000 })
        {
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

pub(super) fn read_media(root: &Path, declared_logo: Option<&str>) -> RepositoryMedia {
    let mut media = Vec::new();
    let mut declared_logo_loaded = false;
    let mut icon_source = None;
    if let Some(path) = declared_logo
        && let Some((extension, bytes)) =
            read_raster(root, path, moogle_mod_package::MAX_ICON_BYTES, 2_000_000)
    {
        media.push((format!("media/icon.{extension}"), bytes));
        declared_logo_loaded = true;
        icon_source = Some(path.to_ascii_lowercase());
    }

    let mut preview_count = 0;
    for stem in ["icon", "preview", "preview-1", "preview-2", "preview-3"] {
        if stem == "icon"
            && media
                .iter()
                .any(|(name, _)| name.starts_with("media/icon."))
        {
            continue;
        }
        if stem != "icon" && preview_count == 3 {
            break;
        }
        let limit: u64 = if stem == "icon" {
            moogle_mod_package::MAX_ICON_BYTES
        } else {
            2 * 1024 * 1024
        };
        let mut found = None;
        for directory in ["", "media"] {
            for extension in ["png", "jpg", "jpeg", "webp"] {
                let path = if directory.is_empty() {
                    format!("{stem}.{extension}")
                } else {
                    format!("{directory}/{stem}.{extension}")
                };
                if icon_source
                    .as_deref()
                    .is_some_and(|source| source.eq_ignore_ascii_case(&path))
                {
                    continue;
                }
                let Some((detected_extension, bytes)) = read_raster(
                    root,
                    &path,
                    limit,
                    if stem == "icon" { 2_000_000 } else { 8_000_000 },
                ) else {
                    continue;
                };
                found = Some((format!("media/{stem}.{detected_extension}"), bytes));
                break;
            }
            if found.is_some() {
                break;
            }
        }
        if let Some(image) = found {
            if stem != "icon" {
                preview_count += 1;
            }
            media.push(image);
        }
    }
    RepositoryMedia {
        files: media,
        declared_logo_loaded,
    }
}

fn read_raster(
    root: &Path,
    relative: &str,
    limit: u64,
    max_pixels: usize,
) -> Option<(&'static str, Vec<u8>)> {
    let components = relative.split('/').collect::<Vec<_>>();
    if components.is_empty()
        || components
            .iter()
            .any(|component| component.is_empty() || matches!(*component, "." | ".."))
    {
        return None;
    }
    let mut path = root.to_path_buf();
    for (index, component) in components.iter().enumerate() {
        path.push(component);
        let metadata = fs::symlink_metadata(&path).ok()?;
        if metadata.file_type().is_symlink()
            || index + 1 < components.len() && !metadata.is_dir()
            || index + 1 == components.len() && !metadata.is_file()
        {
            return None;
        }
    }
    let metadata = fs::metadata(&path).ok()?;
    if !metadata.is_file() || metadata.len() > limit {
        return None;
    }
    let mut bytes = Vec::new();
    File::open(path)
        .ok()?
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() as u64 > limit {
        return None;
    }
    let extension = match moogle_mod_package::image_mime(&bytes, max_pixels)? {
        "image/png" => "png",
        "image/jpeg" => "jpg",
        _ => "webp",
    };
    Some((extension, bytes))
}

#[cfg(test)]
mod tests {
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
