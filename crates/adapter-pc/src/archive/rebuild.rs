//! Builds a changed copy of an archive, and of the archives inside it.

use moogle_adapter_api::{ContentProvider, Observer};
use moogle_domain::{ArchiveFormat, ArchiveRecipe};
use moogle_formats_bar::{BarError, Selector as BarSelector, create_to_new_file as create_bar};
use std::path::{Path, PathBuf};

use crate::adapter::OriginalAssetProvider;
use crate::error::{Error, Result};
use crate::progress::stop_check;

pub(crate) use super::MAX_NESTED_ARCHIVE_BYTES;
use super::bar::{bar_replacements, write_bar};
use super::bbs_arc::rebuild_bbs_arc_recipe_file;
use super::files::{next_archive_path, read_archive_entry, read_file_bounded, write_new_file};
use super::format::{archive_recipe_can_create, bar_motionset};
use super::imgz::rebuild_imgz_recipe_file;

/// Where the parts of a rebuilt archive come from.
pub(crate) struct ArchiveBuildContext<'a> {
    /// The game files, for recipes that copy an original asset.
    pub(crate) installation: Option<&'a dyn OriginalAssetProvider>,
    /// The files of the mods.
    pub(crate) content: &'a dyn ContentProvider,
    pub(crate) temporary: &'a Path,
}

/// Applies `recipe` to `input` and returns the path of the new file.
pub(crate) fn rebuild_archive_recipe_file(
    context: &ArchiveBuildContext<'_>,
    input: &Path,
    recipe: &ArchiveRecipe,
    sequence: &mut u64,
    observer: &mut Observer<'_>,
) -> Result<PathBuf> {
    match recipe.format {
        ArchiveFormat::Imgz => rebuild_imgz_recipe_file(context, input, recipe, sequence, observer),
        ArchiveFormat::BbsArc => {
            rebuild_bbs_arc_recipe_file(context, input, recipe, sequence, observer)
        }
        ArchiveFormat::BarV1 | ArchiveFormat::BarV1Player | ArchiveFormat::BarV1Raw => {
            let edits = bar_replacements(
                context,
                input,
                recipe,
                "preparing-nested-archive-recipe",
                sequence,
                observer,
            )?;
            let output = next_archive_path(context.temporary, sequence, "output")?;
            write_bar(input, &output, &edits, "building-nested-archive", observer)?;
            Ok(output)
        }
    }
}

/// Rebuilds an archive stored inside `parent` and returns its new bytes. A BAR
/// that does not exist is created when the recipe describes all of it.
pub(super) fn rebuild_nested_archive_entry(
    context: &ArchiveBuildContext<'_>,
    parent: &Path,
    selector: BarSelector,
    recipe: &ArchiveRecipe,
    sequence: &mut u64,
    observer: &mut Observer<'_>,
) -> Result<Vec<u8>> {
    let bytes = read_archive_entry(
        parent,
        selector,
        MAX_NESTED_ARCHIVE_BYTES,
        "reading-nested-archive",
        observer,
    );
    let input = next_archive_path(context.temporary, sequence, "input")?;
    match bytes {
        Ok(bytes) => write_new_file(&input, &bytes)?,
        Err(Error::Archive(BarError::Selector)) if archive_recipe_can_create(recipe) => {
            let motionset =
                bar_motionset(recipe.format).ok_or(Error::Invalid("new BAR recipe format"))?;
            let stop = stop_check(observer, "creating-nested-archive", 0, 1);
            create_bar(&input, motionset, &[], &stop)?;
        }
        Err(error) => return Err(error),
    }
    rebuild_and_read(
        context,
        &input,
        recipe,
        "reading-rebuilt-archive",
        sequence,
        observer,
    )
}

/// Rebuilds `input`, reads the result and deletes both temporary files.
pub(super) fn rebuild_and_read(
    context: &ArchiveBuildContext<'_>,
    input: &Path,
    recipe: &ArchiveRecipe,
    phase: &'static str,
    sequence: &mut u64,
    observer: &mut Observer<'_>,
) -> Result<Vec<u8>> {
    let output = rebuild_archive_recipe_file(context, input, recipe, sequence, observer)?;
    let result = read_file_bounded(&output, MAX_NESTED_ARCHIVE_BYTES, phase, observer);
    std::fs::remove_file(&output)?;
    std::fs::remove_file(input)?;
    result
}
