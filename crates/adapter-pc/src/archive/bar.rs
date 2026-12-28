//! BAR archives.

use moogle_adapter_api::Observer;
use moogle_domain::ArchiveRecipe;
use moogle_formats_bar::{Replacement, rebuild_to_new_file};
use std::fs::File;
use std::path::Path;

use crate::error::Result;
use crate::progress::{check, stop_check};

use super::entry::materialize_archive_entry;
use super::format::{archive_action_can_create_missing, bar_selector};
use super::rebuild::ArchiveBuildContext;

/// Prepares the new content of every entry that `recipe` changes.
pub(crate) fn bar_replacements(
    context: &ArchiveBuildContext<'_>,
    input: &Path,
    recipe: &ArchiveRecipe,
    phase: &'static str,
    sequence: &mut u64,
    observer: &mut Observer<'_>,
) -> Result<Vec<Replacement>> {
    let mut edits = Vec::with_capacity(recipe.entries.len());
    for (index, entry) in recipe.entries.iter().enumerate() {
        let selector = bar_selector(&entry.selector);
        let bytes =
            materialize_archive_entry(context, input, selector, &entry.action, sequence, observer)?;
        edits.push(Replacement {
            selector,
            bytes,
            insert_if_missing: archive_action_can_create_missing(&entry.action),
        });
        check(
            observer,
            phase,
            index as u64 + 1,
            recipe.entries.len() as u64,
        )?;
    }
    Ok(edits)
}

/// Copies `input` to `output`, a new file, with `edits` applied.
pub(crate) fn write_bar(
    input: &Path,
    output: &Path,
    edits: &[Replacement],
    phase: &'static str,
    observer: &mut Observer<'_>,
) -> Result<()> {
    let mut input = File::open(input)?;
    let length = input.metadata()?.len();
    let stop = stop_check(observer, phase, 0, 1);
    rebuild_to_new_file(&mut input, length, output, edits, &stop)?;
    Ok(())
}
