//! IMGZ archives: a list of images.

use moogle_adapter_api::Observer;
use moogle_domain::{ArchiveEntryAction, ArchiveEntrySelector, ArchiveRecipe};
use moogle_formats_kh2_image::{ImageError, MAX_IMGZ_BYTES, patch_imgz};
use std::path::{Path, PathBuf};

use crate::content::read_verified_content;
use crate::error::{Error, Result};
use crate::progress::{check, stop_check};

use super::files::{next_archive_path, read_file_bounded, write_new_file};
use super::rebuild::ArchiveBuildContext;

pub(super) fn rebuild_imgz_recipe_file(
    context: &ArchiveBuildContext<'_>,
    input: &Path,
    recipe: &ArchiveRecipe,
    sequence: &mut u64,
    observer: &mut Observer<'_>,
) -> Result<PathBuf> {
    let input = read_file_bounded(input, MAX_IMGZ_BYTES, "reading-imgz", observer)?;
    let mut replacements = Vec::with_capacity(recipe.entries.len());
    for (index, entry) in recipe.entries.iter().enumerate() {
        let ArchiveEntrySelector::Position(position) = entry.selector else {
            return Err(Error::Invalid("IMGZ selector"));
        };
        let ArchiveEntryAction::Replace(source) = &entry.action else {
            return Err(Error::Invalid("IMGZ action"));
        };
        let image = read_verified_content(context.content, source, "IMGZ payload size", observer)?;
        replacements.push((position, image));
        check(
            observer,
            "preparing-imgz-recipe",
            index as u64 + 1,
            recipe.entries.len() as u64,
        )?;
    }
    let stop = stop_check(observer, "building-imgz", 0, 1);
    let bytes = match patch_imgz(&input, &replacements, &stop) {
        Err(ImageError::Cancelled) => return Err(Error::Cancelled),
        result => result?,
    };
    let output = next_archive_path(context.temporary, sequence, "imgz-output")?;
    write_new_file(&output, &bytes)?;
    Ok(output)
}
