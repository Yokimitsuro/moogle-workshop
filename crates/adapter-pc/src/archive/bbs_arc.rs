//! Birth by Sleep ARC archives.

use moogle_adapter_api::Observer;
use moogle_domain::{ArchiveEntryAction, ArchiveEntrySelector, ArchiveFormat, ArchiveRecipe};
use moogle_formats_bbs_arc::{Replacement, read_entry_bounded, rebuild_to_new_file};
use std::fs::File;
use std::path::{Path, PathBuf};

use crate::content::read_verified_content;
use crate::error::{Error, Result};
use crate::progress::{check, stop_check};

use super::MAX_NESTED_ARCHIVE_BYTES;
use super::files::{next_archive_path, write_new_file};
use super::rebuild::{ArchiveBuildContext, rebuild_and_read};

pub(super) fn rebuild_bbs_arc_recipe_file(
    context: &ArchiveBuildContext<'_>,
    input_path: &Path,
    recipe: &ArchiveRecipe,
    sequence: &mut u64,
    observer: &mut Observer<'_>,
) -> Result<PathBuf> {
    let mut replacements = Vec::with_capacity(recipe.entries.len());
    for (index, entry) in recipe.entries.iter().enumerate() {
        let ArchiveEntrySelector::Name(name) = &entry.selector else {
            return Err(Error::Invalid("BBS ARC selector"));
        };
        let bytes = match &entry.action {
            ArchiveEntryAction::Replace(source) => {
                read_verified_content(context.content, source, "BBS ARC payload size", observer)?
            }
            ArchiveEntryAction::CopyOriginal(source) => context
                .installation
                .ok_or_else(|| Error::Unsupported("original source overlay".into()))?
                .read_original_asset(source, observer)?,
            ArchiveEntryAction::Transform(nested) if nested.format == ArchiveFormat::BbsArc => {
                rebuild_nested(context, input_path, name, nested, sequence, observer)?
            }
            _ => return Err(Error::Invalid("BBS ARC action")),
        };
        replacements.push(Replacement {
            name: name.clone(),
            bytes,
        });
        check(
            observer,
            "preparing-bbs-arc-recipe",
            index as u64 + 1,
            recipe.entries.len() as u64,
        )?;
    }
    let output = next_archive_path(context.temporary, sequence, "bbs-arc-output")?;
    let mut input = File::open(input_path)?;
    let length = input.metadata()?.len();
    let stop = stop_check(observer, "building-bbs-arc", 0, 1);
    rebuild_to_new_file(&mut input, length, &output, &replacements, &stop)?;
    Ok(output)
}

fn rebuild_nested(
    context: &ArchiveBuildContext<'_>,
    parent: &Path,
    name: &str,
    recipe: &ArchiveRecipe,
    sequence: &mut u64,
    observer: &mut Observer<'_>,
) -> Result<Vec<u8>> {
    let mut input = File::open(parent)?;
    let length = input.metadata()?.len();
    let bytes = read_entry_bounded(
        &mut input,
        length,
        name,
        MAX_NESTED_ARCHIVE_BYTES,
        &stop_check(observer, "reading-nested-bbs-arc", 0, 1),
    )?;
    let nested = next_archive_path(context.temporary, sequence, "bbs-arc-input")?;
    write_new_file(&nested, &bytes)?;
    rebuild_and_read(
        context,
        &nested,
        recipe,
        "reading-rebuilt-bbs-arc",
        sequence,
        observer,
    )
}
