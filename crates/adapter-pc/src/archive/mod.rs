//! Changes files inside the game's archives: KH2 BAR and IMGZ, and BBS ARC.

mod bar;
mod bbs_arc;
mod entry;
mod files;
mod format;
mod imgz;
mod list_target;
mod lists;
pub(super) mod rebuild;
pub(super) mod validate;

pub(crate) use bar::{bar_replacements, write_bar};
pub(crate) use format::{archive_recipe_can_create, bar_motionset, is_bar_format};
pub(crate) use lists::{apply_root_list_patches, maximum_table_size, validate_root_list_patch};
pub(crate) use rebuild::{ArchiveBuildContext, rebuild_archive_recipe_file};
pub(crate) use validate::validate_archive_recipe;

/// Largest archive inside another archive.
pub(crate) const MAX_NESTED_ARCHIVE_BYTES: usize = 64 * 1024 * 1024;
