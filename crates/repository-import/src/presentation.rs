//! Optional local repository artwork, copied as media rather than patch operations.
use base64::{Engine, engine::general_purpose::STANDARD};
use std::fs::{self, File};
use std::io::Read;
use std::path::Path;

/// The review uses exactly the same optional raster files as the imported package.
/// No remote URL is loaded and a preview is never substituted for a missing icon.
pub(super) fn review_artwork(root: &Path) -> (Option<String>, Vec<String>) {
    let mut icon = None;
    let mut previews = Vec::new();
    for (name, bytes) in read_media(root) {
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
    (icon, previews)
}

pub(super) fn read_media(root: &Path) -> Vec<(String, Vec<u8>)> {
    let mut media = Vec::new();
    let mut preview_count = 0;
    for stem in ["icon", "preview", "preview-1", "preview-2", "preview-3"] {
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
            let parent = root.join(directory);
            if fs::symlink_metadata(&parent).is_ok_and(|metadata| metadata.file_type().is_symlink())
            {
                continue;
            }
            for extension in ["png", "jpg", "jpeg", "webp"] {
                let path = parent.join(format!("{stem}.{extension}"));
                let Ok(metadata) = fs::symlink_metadata(&path) else {
                    continue;
                };
                if !metadata.is_file()
                    || metadata.file_type().is_symlink()
                    || metadata.len() > limit
                {
                    continue;
                }
                let Ok(file) = File::open(&path) else {
                    continue;
                };
                let mut bytes = Vec::new();
                if file.take(limit + 1).read_to_end(&mut bytes).is_err()
                    || bytes.len() as u64 > limit
                {
                    continue;
                }
                let Some(mime) = moogle_mod_package::image_mime(
                    &bytes,
                    if stem == "icon" { 2_000_000 } else { 8_000_000 },
                ) else {
                    continue;
                };
                let extension = match mime {
                    "image/png" => "png",
                    "image/jpeg" => "jpg",
                    _ => "webp",
                };
                found = Some((format!("media/{stem}.{extension}"), bytes));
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
    media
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
        let media = read_media(directory.path());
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
        assert_eq!(read_media(directory.path()).len(), 2);
        fs::write(
            directory.path().join("icon.png"),
            vec![0_u8; moogle_mod_package::MAX_ICON_BYTES as usize + 1],
        )
        .unwrap();
        assert_eq!(read_media(directory.path()).len(), 1);
    }

    #[test]
    fn review_keeps_icon_and_previews_separate_and_missing_art_is_optional() {
        let directory = tempfile::tempdir().unwrap();
        assert_eq!(review_artwork(directory.path()), (None, vec![]));
        let mut header = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        header.extend(1_u32.to_be_bytes());
        header.extend(1_u32.to_be_bytes());
        header.resize(64, 0);
        fs::write(directory.path().join("preview.png"), &header).unwrap();
        let (icon, previews) = review_artwork(directory.path());
        assert!(icon.is_none()); // Never reuse the preview in the icon slot.
        assert_eq!(previews.len(), 1);
        assert_eq!(
            previews[0],
            format!("data:image/png;base64,{}", STANDARD.encode(&header))
        );
        fs::write(directory.path().join("icon.png"), &header).unwrap();
        let (icon, previews) = review_artwork(directory.path());
        assert!(icon.is_some());
        assert_eq!(previews.len(), 1);
        fs::write(directory.path().join("icon.png"), b"<svg><script/></svg>").unwrap();
        assert!(review_artwork(directory.path()).0.is_none());
    }
}
