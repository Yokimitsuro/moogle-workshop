//! Changes in the game's data tables.

use moogle_adapter_api::{ContentProvider, Observer};
use moogle_domain::{ContentRef, ListPatchKind};
use moogle_formats_bar::Selector as BarSelector;
use moogle_formats_kh2_list as kh2;
use std::path::Path;

use crate::content::read_verified_content;
use crate::error::{Error, Result};
use crate::games::{KH1_GAME, KH2_GAME};
use crate::progress::stop_check;
use crate::routes::RouteTarget;

use super::files::read_archive_entry;

fn patch_kh2_list_table(
    kind: &ListPatchKind,
    original: &[u8],
    yaml: &[u8],
    cancel: &impl Fn() -> bool,
) -> Result<Vec<u8>> {
    let patched = match kind {
        ListPatchKind::Kh1ArdResource => {
            return Err(Error::Unsupported(
                "KH1 ARD resource is not a KH2 list table".into(),
            ));
        }
        ListPatchKind::Kh2Treasure => kh2::patch_treasure_table(original, yaml, cancel),
        ListPatchKind::Kh2Command => kh2::patch_command_table(original, yaml, cancel),
        ListPatchKind::Kh2Skeleton => kh2::patch_skeleton_table(original, yaml, cancel),
        ListPatchKind::Kh2ObjectEntry => kh2::patch_object_entry_table(original, yaml, cancel),
        ListPatchKind::Kh2LocalSet => kh2::patch_local_set_table(original, yaml, cancel),
        ListPatchKind::Kh2Item => kh2::patch_item_table(original, yaml, cancel),
        ListPatchKind::Kh2Shop => kh2::patch_shop_table(original, yaml, cancel),
        ListPatchKind::Kh2Libretto => kh2::patch_libretto_table(original, yaml, cancel),
        ListPatchKind::Kh2Selection => kh2::patch_selection_table(original, yaml, cancel),
        ListPatchKind::Kh2Jigsaw => kh2::patch_jigsaw_table(original, yaml, cancel),
        ListPatchKind::Kh2FormLevel => kh2::patch_form_level_table(original, yaml, cancel),
        ListPatchKind::Kh2LevelParams => kh2::patch_level_params_table(original, yaml, cancel),
        ListPatchKind::Kh2LevelUp => kh2::patch_level_up_table(original, yaml, cancel),
        ListPatchKind::Kh2Bonus => kh2::patch_bonus_table(original, yaml, cancel),
        ListPatchKind::Kh2Prize => kh2::patch_prize_table(original, yaml, cancel),
        ListPatchKind::Kh2BattleLevel => kh2::patch_battle_level_table(original, yaml, cancel),
        ListPatchKind::Kh2Magic => kh2::patch_magic_table(original, yaml, cancel),
        ListPatchKind::Kh2Limit => kh2::patch_limit_table(original, yaml, cancel),
        ListPatchKind::Kh2Voice => kh2::patch_voice_table(original, yaml, cancel),
        ListPatchKind::Kh2EnemyParams => kh2::patch_enemy_params_table(original, yaml, cancel),
        ListPatchKind::Kh2SystemParams => kh2::patch_system_params_table(original, yaml, cancel),
        ListPatchKind::Kh2Fmab => kh2::patch_fmab_table(original, yaml, cancel),
        ListPatchKind::Kh2PartyParams => kh2::patch_party_params_table(original, yaml, cancel),
        ListPatchKind::Kh2PlayerParams => kh2::patch_player_params_table(original, yaml, cancel),
        ListPatchKind::Kh2AttackParams => kh2::patch_attack_params_table(original, yaml, cancel),
        ListPatchKind::Kh2SoundInfo => kh2::patch_sound_info_table(original, yaml, cancel),
        ListPatchKind::Kh2Went => kh2::patch_went_table(original, yaml, cancel),
        ListPatchKind::Kh2Member => kh2::patch_member_table(original, yaml, cancel),
        ListPatchKind::Kh2AreaInfo => kh2::patch_area_info_table(original, yaml, cancel),
        ListPatchKind::Kh2Place => kh2::patch_place_table(original, yaml, cancel),
        ListPatchKind::Kh2SynthesisRecipe => {
            kh2::patch_synthesis_recipe_table(original, yaml, cancel)
        }
        ListPatchKind::Kh2SynthesisCondition => {
            kh2::patch_synthesis_condition_table(original, yaml, cancel)
        }
        ListPatchKind::Kh2SynthesisLevel => {
            kh2::patch_synthesis_level_table(original, yaml, cancel)
        }
    };
    Ok(patched?)
}

/// Largest table that a patch may change.
pub(crate) fn maximum_table_size(kind: &ListPatchKind) -> usize {
    match kind {
        ListPatchKind::Kh1ArdResource => moogle_formats_kh1_ard::MAX_ARD_BYTES,
        _ => kh2::MAX_TABLE_BYTES,
    }
}

/// Applies `patches` in order to a table that is a whole file.
pub(crate) fn apply_root_list_patches(
    kind: &ListPatchKind,
    patches: &[ContentRef],
    mut bytes: Vec<u8>,
    content: &dyn ContentProvider,
    observer: &mut Observer<'_>,
) -> Result<Vec<u8>> {
    if bytes.len() > maximum_table_size(kind) {
        return Err(Error::Invalid("list table size"));
    }
    for (index, patch) in patches.iter().enumerate() {
        let yaml = read_verified_content(content, patch, "list patch payload size", observer)?;
        let stop = stop_check(
            observer,
            "patching-list-table",
            index as u64,
            patches.len() as u64,
        );
        bytes = if *kind == ListPatchKind::Kh1ArdResource {
            moogle_formats_kh1_ard::patch_resource_names(&bytes, &yaml, &stop)?
        } else {
            patch_kh2_list_table(kind, &bytes, &yaml, &stop)?
        };
    }
    Ok(bytes)
}

/// Applies `patches` in order to a table stored inside a BAR archive.
pub(super) fn patch_archive_list_entry(
    input: &Path,
    selector: BarSelector,
    kind: &ListPatchKind,
    patches: &[ContentRef],
    content: &dyn ContentProvider,
    observer: &mut Observer<'_>,
) -> Result<Vec<u8>> {
    let mut bytes = read_archive_entry(
        input,
        selector,
        kh2::MAX_TABLE_BYTES,
        "reading-list-table",
        observer,
    )?;
    for (index, patch) in patches.iter().enumerate() {
        let yaml = read_verified_content(content, patch, "list patch payload size", observer)?;
        if let Some(table) = whole_file_table(kind) {
            return Err(Error::Unsupported(format!("nested {table} patch")));
        }
        let stop = stop_check(
            observer,
            "patching-list-table",
            index as u64,
            patches.len() as u64,
        );
        bytes = patch_kh2_list_table(kind, &bytes, &yaml, &stop)?;
    }
    Ok(bytes)
}

/// Names the tables that are never inside an archive.
fn whole_file_table(kind: &ListPatchKind) -> Option<&'static str> {
    match kind {
        ListPatchKind::Kh1ArdResource => Some("KH1 ARD resource"),
        ListPatchKind::Kh2ObjectEntry => Some("object-entry list"),
        ListPatchKind::Kh2Selection => Some("selection list"),
        ListPatchKind::Kh2Jigsaw => Some("jigsaw list"),
        _ => None,
    }
}

/// Checks that a table which is a whole file belongs to the right game and file.
pub(crate) fn validate_root_list_patch(
    game: &str,
    path: &str,
    target: &RouteTarget,
    kind: &ListPatchKind,
    patches: &[ContentRef],
) -> Result<()> {
    let supported = match (game, path, kind) {
        (KH1_GAME, path, ListPatchKind::Kh1ArdResource) => {
            path.to_ascii_lowercase().ends_with(".ard")
        }
        (KH2_GAME, path, ListPatchKind::Kh2ObjectEntry) => {
            path.eq_ignore_ascii_case("00objentry.bin")
        }
        (KH2_GAME, path, ListPatchKind::Kh2Selection) => path.eq_ignore_ascii_case("14mission.bin"),
        (KH2_GAME, path, ListPatchKind::Kh2Jigsaw) => path.eq_ignore_ascii_case("15jigsaw.bin"),
        (
            KH2_GAME,
            path,
            ListPatchKind::Kh2SynthesisRecipe
            | ListPatchKind::Kh2SynthesisCondition
            | ListPatchKind::Kh2SynthesisLevel,
        ) => path.eq_ignore_ascii_case("synthesis.bin"),
        _ => false,
    };
    if *target != RouteTarget::Base || !supported || patches.is_empty() {
        return Err(Error::Unsupported(format!("root list patch: {path}")));
    }
    Ok(())
}
