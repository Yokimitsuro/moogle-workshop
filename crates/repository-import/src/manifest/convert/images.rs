//! Images that are converted to the formats of KH2.

use moogle_formats_kh2_image::MAX_IMGZ_IMAGES;
use std::collections::BTreeSet;

use super::invalid;
use crate::error::ImportError;
use crate::manifest::actions::{NativeAction, NativeImageSource, NativeIndexedImageSource};
use crate::manifest::schema::{Source, SourceOption};

pub(super) fn imgd(sources: &[Source]) -> Result<NativeAction, ImportError> {
    match sources {
        [source] => Ok(NativeAction::Imgd(image(source)?)),
        _ => Err(invalid("IMGD requires one image source.")),
    }
}

pub(super) fn fac(sources: &[Source]) -> Result<NativeAction, ImportError> {
    if sources.is_empty() {
        return Err(invalid("FAC requires at least one image source."));
    }
    let images = sources.iter().map(image).collect::<Result<_, _>>()?;
    Ok(NativeAction::Fac(images))
}

pub(super) fn imgz(sources: &[Source]) -> Result<NativeAction, ImportError> {
    if sources.is_empty() {
        return Err(invalid("IMGZ requires at least one image source."));
    }
    let mut next = 0_usize;
    let mut images = Vec::with_capacity(sources.len());
    let mut seen = BTreeSet::new();
    for source in sources {
        if !source.is_file_with(&[SourceOption::Index, SourceOption::Swizzled]) {
            return Err(invalid(
                "An IMGZ input must contain one plain PNG or IMGD source path, an optional index, and optional isSwizzled metadata.",
            ));
        }
        // Zero means the same as no index: the image after the previous one.
        let index = match source.index {
            None | Some(0) => next,
            Some(index) => index as usize,
        };
        if index >= MAX_IMGZ_IMAGES {
            return Err(invalid(
                "An IMGZ image index exceeds the supported safety limit.",
            ));
        }
        if !seen.insert(index) {
            return Err(invalid(
                "An IMGZ recipe selects the same image more than once.",
            ));
        }
        images.push(NativeIndexedImageSource {
            index: index as u32,
            image: pc_image(source),
        });
        next = index + 1;
    }
    Ok(NativeAction::Imgz(images))
}

fn image(source: &Source) -> Result<NativeImageSource, ImportError> {
    if !source.is_file_with(&[SourceOption::Swizzled]) {
        return Err(invalid(
            "An image input must contain one plain PNG or IMGD source path and optional isSwizzled metadata.",
        ));
    }
    Ok(pc_image(source))
}

/// The high-definition image is the one for PC, when the mod has both.
fn pc_image(source: &Source) -> NativeImageSource {
    NativeImageSource {
        path: source.highdef.as_ref().unwrap_or(&source.name).clone(),
        swizzled: source.is_swizzled,
    }
}
