//! Rejects archive recipes that a game does not support, before anything is written.

use moogle_domain::{
    ArchiveEntryAction, ArchiveEntryRecipe, ArchiveEntrySelector, ArchiveFormat, ArchiveRecipe,
    ContentRef,
};
use moogle_formats_kh2_areascript::MAX_AREA_SCRIPT_SOURCE_BYTES;
use moogle_formats_kh2_image::MAX_IMGZ_IMAGES;
use moogle_formats_kh2_spawnpoint::MAX_SPAWNPOINT_YAML_BYTES;
use moogle_formats_pc_package::MAX_PAYLOAD;

use crate::error::{Error, Result};
use crate::games::{BBS_GAME, KH2_GAME};

use super::list_target::is_list_table;

const MAX_ARCHIVE_RECIPE_PAYLOAD: u64 = 64 * 1024 * 1024;
pub(crate) const MAX_ARCHIVE_RECIPE_DEPTH: usize = 16;
const MAX_ARCHIVE_RECIPE_ENTRIES: usize = 65_536;

pub(crate) fn validate_archive_recipe(
    recipe: &ArchiveRecipe,
    target: &str,
    game: &str,
) -> Result<()> {
    let payload = recipe
        .required_staging_bytes()
        .map_err(|_| Error::Invalid("recipe payload size"))?;
    if payload > MAX_ARCHIVE_RECIPE_PAYLOAD {
        return Err(Error::Unsupported(format!("archive recipe: {target}")));
    }
    RecipeCheck {
        target,
        game,
        entries: 0,
        ancestors: Vec::new(),
    }
    .recipe(recipe, 1)
}

/// Walks a recipe and the recipes inside it.
struct RecipeCheck<'a> {
    target: &'a str,
    game: &'a str,
    /// Entries seen so far, in every level.
    entries: usize,
    /// The archives around the current one.
    ancestors: Vec<ArchiveEntrySelector>,
}

impl RecipeCheck<'_> {
    fn unsupported(&self, what: &str) -> Error {
        Error::Unsupported(format!("{what}: {}", self.target))
    }

    fn recipe(&mut self, recipe: &ArchiveRecipe, depth: usize) -> Result<()> {
        if depth > MAX_ARCHIVE_RECIPE_DEPTH || recipe.entries.is_empty() {
            return Err(self.unsupported("archive recipe"));
        }
        match recipe.format {
            ArchiveFormat::Imgz => self.imgz(recipe),
            ArchiveFormat::BbsArc => self.bbs_arc(recipe, depth),
            ArchiveFormat::BarV1 => self.bar(recipe, depth),
            ArchiveFormat::BarV1Player | ArchiveFormat::BarV1Raw => {
                if self.game != KH2_GAME {
                    return Err(self.unsupported("motion-set BAR recipe"));
                }
                self.bar(recipe, depth)
            }
        }
    }

    fn nested(
        &mut self,
        entry: &ArchiveEntryRecipe,
        recipe: &ArchiveRecipe,
        depth: usize,
    ) -> Result<()> {
        self.ancestors.push(entry.selector.clone());
        let result = self.recipe(recipe, depth + 1);
        self.ancestors.pop();
        result
    }

    fn count_entry(&mut self, what: &str) -> Result<()> {
        self.entries = self
            .entries
            .checked_add(1)
            .ok_or(Error::Invalid("archive recipe entry count"))?;
        if self.entries > MAX_ARCHIVE_RECIPE_ENTRIES {
            return Err(self.unsupported(what));
        }
        Ok(())
    }

    fn imgz(&mut self, recipe: &ArchiveRecipe) -> Result<()> {
        const WHAT: &str = "IMGZ recipe";
        if self.game != KH2_GAME {
            return Err(self.unsupported(WHAT));
        }
        let mut total = 0_u64;
        for entry in &recipe.entries {
            self.count_entry(WHAT)?;
            let ArchiveEntrySelector::Position(position) = entry.selector else {
                return Err(self.unsupported(WHAT));
            };
            if usize::try_from(position).map_or(true, |position| position >= MAX_IMGZ_IMAGES) {
                return Err(self.unsupported(WHAT));
            }
            let ArchiveEntryAction::Replace(content) = &entry.action else {
                return Err(self.unsupported(WHAT));
            };
            if content.size > MAX_PAYLOAD {
                return Err(self.unsupported(WHAT));
            }
            add_size(&mut total, content.size)?;
            if total > MAX_ARCHIVE_RECIPE_PAYLOAD {
                return Err(self.unsupported(WHAT));
            }
        }
        Ok(())
    }

    fn bbs_arc(&mut self, recipe: &ArchiveRecipe, depth: usize) -> Result<()> {
        const WHAT: &str = "BBS ARC recipe";
        if self.game != BBS_GAME {
            return Err(self.unsupported(WHAT));
        }
        let mut total = 0_u64;
        for entry in &recipe.entries {
            self.count_entry(WHAT)?;
            let ArchiveEntrySelector::Name(name) = &entry.selector else {
                return Err(self.unsupported(WHAT));
            };
            if !moogle_formats_bbs_arc::valid_name(name) {
                return Err(self.unsupported(WHAT));
            }
            match &entry.action {
                ArchiveEntryAction::Replace(content) => {
                    if content.size > MAX_PAYLOAD {
                        return Err(self.unsupported(WHAT));
                    }
                    add_size(&mut total, content.size)?;
                }
                ArchiveEntryAction::CopyOriginal(_) => {}
                ArchiveEntryAction::Transform(nested) if nested.format == ArchiveFormat::BbsArc => {
                    self.nested(entry, nested, depth)?;
                }
                _ => return Err(self.unsupported(WHAT)),
            }
            if total > MAX_ARCHIVE_RECIPE_PAYLOAD {
                return Err(self.unsupported(WHAT));
            }
        }
        Ok(())
    }

    fn bar(&mut self, recipe: &ArchiveRecipe, depth: usize) -> Result<()> {
        const WHAT: &str = "archive recipe";
        let mut total = 0_u64;
        for entry in &recipe.entries {
            self.count_entry(WHAT)?;
            self.bar_entry(entry, depth, &mut total)?;
            if total > MAX_ARCHIVE_RECIPE_PAYLOAD {
                return Err(self.unsupported(WHAT));
            }
        }
        Ok(())
    }

    fn bar_entry(
        &mut self,
        entry: &ArchiveEntryRecipe,
        depth: usize,
        total: &mut u64,
    ) -> Result<()> {
        let kh2 = self.game == KH2_GAME;
        match &entry.action {
            ArchiveEntryAction::Replace(content) => {
                add_size(total, content.size)?;
                if content.size > MAX_PAYLOAD {
                    return Err(self.unsupported("archive recipe"));
                }
                Ok(())
            }
            ArchiveEntryAction::CopyOriginal(_) => Ok(()),
            ArchiveEntryAction::ListPatch { kind, patches } => {
                if !kh2 || !is_list_table(*kind, self.target, &self.ancestors, &entry.selector) {
                    return Err(self.unsupported("list patch"));
                }
                let maximum = moogle_formats_kh2_list::MAX_PATCH_BYTES;
                self.sources(patches, maximum, "list patch", total)
            }
            ArchiveEntryAction::MessagePatch { patches, .. } => {
                if !kh2 {
                    return Err(self.unsupported("message patch"));
                }
                let maximum = moogle_formats_kh2_message::MAX_PATCH_BYTES;
                self.sources(patches, maximum, "message patch", total)
            }
            ArchiveEntryAction::SpawnPoint { source } => {
                if !kh2 {
                    return Err(self.unsupported("spawnpoint"));
                }
                let source = std::slice::from_ref(source);
                self.sources(source, MAX_SPAWNPOINT_YAML_BYTES, "spawnpoint", total)
            }
            ArchiveEntryAction::AreaDataScript { sources } => {
                if !kh2 {
                    return Err(self.unsupported("area-data script"));
                }
                let maximum = MAX_AREA_SCRIPT_SOURCE_BYTES;
                self.sources(sources, maximum, "area-data script", total)
            }
            ArchiveEntryAction::Transform(nested) => self.nested(entry, nested, depth),
        }
    }

    /// Checks the text files of a patch: at least one, and none too large.
    fn sources(
        &self,
        sources: &[ContentRef],
        maximum: usize,
        what: &str,
        total: &mut u64,
    ) -> Result<()> {
        if sources.is_empty() {
            return Err(self.unsupported(what));
        }
        for source in sources {
            if source.size > maximum as u64 {
                return Err(self.unsupported(what));
            }
            add_size(total, source.size)?;
        }
        Ok(())
    }
}

fn add_size(total: &mut u64, size: u64) -> Result<()> {
    *total = total
        .checked_add(size)
        .ok_or(Error::Invalid("recipe payload size"))?;
    Ok(())
}
