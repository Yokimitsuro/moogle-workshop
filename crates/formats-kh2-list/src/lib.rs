//! Changes the data tables of KH2.
//!
//! Each patch is a YAML file with the values that change. Nothing here opens files of the game.

mod area_info;
mod attack;
mod battle_level;
mod bonus;
mod bytes;
mod command;
mod enemy;
mod error;
mod fmab;
mod form_level;
mod item;
mod jigsaw;
mod level_params;
mod level_up;
mod libretto;
mod limit;
mod limits;
mod local_set;
mod magic;
mod member;
mod names;
mod object;
mod party_params;
mod patch;
mod place;
mod player_params;
mod prize;
mod records;
mod selection;
mod shop;
mod skeleton;
mod sound_info;
mod synthesis;
mod system;
#[cfg(test)]
mod tests;
mod treasure;
mod voice;
mod went;
mod worlds;

pub use area_info::patch_area_info_table;
pub use attack::patch_attack_params_table;
pub use battle_level::patch_battle_level_table;
pub use bonus::patch_bonus_table;
pub use command::patch_command_table;
pub use enemy::patch_enemy_params_table;
pub use fmab::patch_fmab_table;
pub use form_level::patch_form_level_table;
pub use item::patch_item_table;
pub use jigsaw::patch_jigsaw_table;
pub use level_params::patch_level_params_table;
pub use level_up::patch_level_up_table;
pub use libretto::patch_libretto_table;
pub use limit::patch_limit_table;
pub use magic::patch_magic_table;
pub use member::patch_member_table;
pub use party_params::patch_party_params_table;
pub use place::patch_place_table;
pub use player_params::patch_player_params_table;
pub use prize::patch_prize_table;
pub use selection::patch_selection_table;
pub use shop::patch_shop_table;
pub use skeleton::patch_skeleton_table;
pub use sound_info::patch_sound_info_table;
pub use synthesis::{
    patch_synthesis_condition_table, patch_synthesis_level_table, patch_synthesis_recipe_table,
};
pub use system::patch_system_params_table;
pub use voice::patch_voice_table;
pub use went::patch_went_table;

pub use error::ListPatchError;
pub use limits::{MAX_PATCH_BYTES, MAX_TABLE_BYTES};
pub use local_set::patch_local_set_table;
pub use object::patch_object_entry_table;
pub use treasure::patch_treasure_table;
