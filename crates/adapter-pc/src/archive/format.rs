//! What each archive format can do.

use moogle_domain::{ArchiveEntryAction, ArchiveEntrySelector, ArchiveFormat, ArchiveRecipe};
use moogle_formats_bar::{MotionsetType, Selector as BarSelector};

pub(crate) fn is_bar_format(format: ArchiveFormat) -> bool {
    matches!(
        format,
        ArchiveFormat::BarV1 | ArchiveFormat::BarV1Player | ArchiveFormat::BarV1Raw
    )
}

pub(crate) fn bar_motionset(format: ArchiveFormat) -> Option<MotionsetType> {
    match format {
        ArchiveFormat::BarV1 => Some(MotionsetType::Default),
        ArchiveFormat::BarV1Player => Some(MotionsetType::Player),
        ArchiveFormat::BarV1Raw => Some(MotionsetType::Raw),
        ArchiveFormat::Imgz | ArchiveFormat::BbsArc => None,
    }
}

pub(crate) fn archive_action_can_create_missing(action: &ArchiveEntryAction) -> bool {
    match action {
        ArchiveEntryAction::Replace(_)
        | ArchiveEntryAction::CopyOriginal(_)
        | ArchiveEntryAction::SpawnPoint { .. } => true,
        ArchiveEntryAction::Transform(recipe) => archive_recipe_can_create(recipe),
        ArchiveEntryAction::ListPatch { .. }
        | ArchiveEntryAction::MessagePatch { .. }
        | ArchiveEntryAction::AreaDataScript { .. } => false,
    }
}

pub(crate) fn archive_recipe_can_create(recipe: &ArchiveRecipe) -> bool {
    is_bar_format(recipe.format)
        && !recipe.entries.is_empty()
        && recipe.entries.iter().all(|entry| {
            matches!(entry.selector, ArchiveEntrySelector::Named { .. })
                && archive_action_can_create_missing(&entry.action)
        })
}

pub(crate) fn bar_selector(selector: &ArchiveEntrySelector) -> BarSelector {
    match selector {
        ArchiveEntrySelector::Position(position) => BarSelector::Position(*position as usize),
        ArchiveEntrySelector::Named { kind, name } => BarSelector::Named {
            kind: *kind,
            name: *name,
        },
        ArchiveEntrySelector::Name(_) => unreachable!("validated BAR selector"),
    }
}
