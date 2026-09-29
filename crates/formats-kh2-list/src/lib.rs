//! Independent, bounded patching for documented KH2 list-table layouts.
//! This crate accepts declarative data only and never opens game files.

use serde::de::{MapAccess, Visitor};
use serde::{Deserialize, Deserializer};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use thiserror::Error;

mod area_info;
mod attack;
mod battle_level;
mod bonus;
mod command;
mod enemy;
mod fmab;
mod form_level;
mod item;
mod jigsaw;
mod level_params;
mod level_up;
mod libretto;
mod limit;
mod magic;
mod member;
mod party_params;
mod place;
mod player_params;
mod prize;
mod selection;
mod shop;
mod skeleton;
mod sound_info;
mod synthesis;
mod system;
mod voice;
mod went;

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

/// Maximum accepted base table size.
pub const MAX_TABLE_BYTES: usize = 8 * 1024 * 1024;
/// Maximum accepted declarative patch size.
pub const MAX_PATCH_BYTES: usize = 1024 * 1024;
const TREASURE_HEADER_BYTES: usize = 4;
const TREASURE_ENTRY_BYTES: usize = 12;
const OBJECT_HEADER_BYTES: usize = 8;
const OBJECT_ENTRY_BYTES: usize = 96;
const LOCAL_SET_HEADER_BYTES: usize = 8;
const LOCAL_SET_ENTRY_BYTES: usize = 4;
const MAX_PATCH_ENTRIES: usize = 4096;

/// Failure while validating or patching a documented list table.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum ListPatchError {
    #[error("list table exceeds the bounded size limit")]
    TableTooLarge,
    #[error("list patch exceeds the bounded size limit")]
    PatchTooLarge,
    #[error("invalid treasure table: {0}")]
    InvalidTable(&'static str),
    #[error("invalid treasure patch: {0}")]
    InvalidPatch(String),
    #[error("treasure patch selects duplicate id {0}")]
    DuplicatePatchId(u16),
    #[error("treasure patch selects missing id {0}")]
    MissingId(u16),
    #[error("invalid object-entry table: {0}")]
    InvalidObjectTable(&'static str),
    #[error(
        "invalid object-entry table: header declares {count} records ({expected} aligned bytes), but the decoded asset contains {actual} bytes"
    )]
    InvalidObjectTableLength {
        count: usize,
        expected: usize,
        actual: usize,
    },
    #[error("invalid object-entry patch: {0}")]
    InvalidObjectPatch(String),
    #[error("invalid localset table: {0}")]
    InvalidLocalSetTable(&'static str),
    #[error("invalid localset patch: {0}")]
    InvalidLocalSetPatch(String),
    #[error("invalid item table: {0}")]
    InvalidItemTable(&'static str),
    #[error("invalid item patch: {0}")]
    InvalidItemPatch(String),
    #[error("invalid libretto table: {0}")]
    InvalidLibrettoTable(&'static str),
    #[error("invalid libretto patch: {0}")]
    InvalidLibrettoPatch(String),
    #[error("invalid shop table: {0}")]
    InvalidShopTable(&'static str),
    #[error("invalid shop patch: {0}")]
    InvalidShopPatch(String),
    #[error("invalid command table: {0}")]
    InvalidCommandTable(&'static str),
    #[error("invalid command patch: {0}")]
    InvalidCommandPatch(String),
    #[error("invalid skeleton table: {0}")]
    InvalidSkeletonTable(&'static str),
    #[error("invalid skeleton patch: {0}")]
    InvalidSkeletonPatch(String),
    #[error("invalid selection table: {0}")]
    InvalidSelectionTable(&'static str),
    #[error("invalid selection patch: {0}")]
    InvalidSelectionPatch(String),
    #[error("invalid form-level table: {0}")]
    InvalidFormLevelTable(&'static str),
    #[error("invalid form-level patch: {0}")]
    InvalidFormLevelPatch(String),
    #[error("invalid level-parameter table: {0}")]
    InvalidLevelParamsTable(&'static str),
    #[error("invalid level-parameter patch: {0}")]
    InvalidLevelParamsPatch(String),
    #[error("invalid level-up table: {0}")]
    InvalidLevelUpTable(&'static str),
    #[error("invalid level-up patch: {0}")]
    InvalidLevelUpPatch(String),
    #[error("invalid bonus table: {0}")]
    InvalidBonusTable(&'static str),
    #[error("invalid bonus patch: {0}")]
    InvalidBonusPatch(String),
    #[error("invalid prize table: {0}")]
    InvalidPrizeTable(&'static str),
    #[error("invalid prize patch: {0}")]
    InvalidPrizePatch(String),
    #[error("invalid battle-level table: {0}")]
    InvalidBattleLevelTable(&'static str),
    #[error("invalid battle-level patch: {0}")]
    InvalidBattleLevelPatch(String),
    #[error("invalid magic table: {0}")]
    InvalidMagicTable(&'static str),
    #[error("invalid magic patch: {0}")]
    InvalidMagicPatch(String),
    #[error("invalid limit table: {0}")]
    InvalidLimitTable(&'static str),
    #[error("invalid limit patch: {0}")]
    InvalidLimitPatch(String),
    #[error("invalid voice table: {0}")]
    InvalidVoiceTable(&'static str),
    #[error("invalid voice patch: {0}")]
    InvalidVoicePatch(String),
    #[error("invalid enemy-parameter table: {0}")]
    InvalidEnemyTable(&'static str),
    #[error("invalid enemy-parameter patch: {0}")]
    InvalidEnemyPatch(String),
    #[error("invalid system-parameter table: {0}")]
    InvalidSystemTable(&'static str),
    #[error("invalid system-parameter patch: {0}")]
    InvalidSystemPatch(String),
    #[error("invalid attack-parameter table: {0}")]
    InvalidAttackTable(&'static str),
    #[error("invalid attack-parameter patch: {0}")]
    InvalidAttackPatch(String),
    #[error("invalid sound-info table: {0}")]
    InvalidSoundInfoTable(&'static str),
    #[error("invalid sound-info patch: {0}")]
    InvalidSoundInfoPatch(String),
    #[error("invalid WENT table: {0}")]
    InvalidWentTable(&'static str),
    #[error("invalid WENT patch: {0}")]
    InvalidWentPatch(String),
    #[error("invalid member table: {0}")]
    InvalidMemberTable(&'static str),
    #[error("invalid member-table patch: {0}")]
    InvalidMemberPatch(String),
    #[error("invalid area-info table: {0}")]
    InvalidAreaInfoTable(&'static str),
    #[error("invalid area-info patch: {0}")]
    InvalidAreaInfoPatch(String),
    #[error("invalid place table: {0}")]
    InvalidPlaceTable(&'static str),
    #[error("invalid place patch: {0}")]
    InvalidPlacePatch(String),
    #[error("invalid jigsaw table: {0}")]
    InvalidJigsawTable(&'static str),
    #[error("invalid jigsaw patch: {0}")]
    InvalidJigsawPatch(String),
    #[error("invalid movement-ability table: {0}")]
    InvalidFmabTable(&'static str),
    #[error("invalid movement-ability patch: {0}")]
    InvalidFmabPatch(String),
    #[error("invalid party-parameter table: {0}")]
    InvalidPartyParamsTable(&'static str),
    #[error("invalid party-parameter patch: {0}")]
    InvalidPartyParamsPatch(String),
    #[error("invalid player-parameter table: {0}")]
    InvalidPlayerParamsTable(&'static str),
    #[error("invalid player-parameter patch: {0}")]
    InvalidPlayerParamsPatch(String),
    #[error("invalid synthesis table: {0}")]
    InvalidSynthesisTable(&'static str),
    #[error("invalid synthesis patch: {0}")]
    InvalidSynthesisPatch(String),
    #[error("list patch cancelled")]
    Cancelled,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct LocalSetEdit {
    program_id: u16,
    map_number: u16,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
enum ObjectType {
    Player,
    Friend,
    Npc,
    Boss,
    Zako,
    Weapon,
    #[serde(rename = "E_WEAPON")]
    EWeapon,
    Sp,
    #[serde(rename = "F_OBJ")]
    FObj,
    Btlnpc,
    Treasure,
    Submenu,
    #[serde(rename = "L_BOSS")]
    LBoss,
    #[serde(rename = "G_OBJ")]
    GObj,
    Memo,
    Rtn,
    Minigame,
    Worldmap,
    Prizebox,
    Summon,
    Shop,
    #[serde(rename = "L_ZAKO")]
    LZako,
    Masseffect,
    #[serde(rename = "E_OBJ")]
    EObj,
    Jigsaw,
}

impl ObjectType {
    fn value(self) -> u8 {
        match self {
            Self::Player => 0,
            Self::Friend => 1,
            Self::Npc => 2,
            Self::Boss => 3,
            Self::Zako => 4,
            Self::Weapon => 5,
            Self::EWeapon => 6,
            Self::Sp => 7,
            Self::FObj => 8,
            Self::Btlnpc => 9,
            Self::Treasure => 10,
            Self::Submenu => 11,
            Self::LBoss => 12,
            Self::GObj => 13,
            Self::Memo => 14,
            Self::Rtn => 15,
            Self::Minigame => 16,
            Self::Worldmap => 17,
            Self::Prizebox => 18,
            Self::Summon => 19,
            Self::Shop => 20,
            Self::LZako => 21,
            Self::Masseffect => 22,
            Self::EObj => 23,
            Self::Jigsaw => 24,
        }
    }
}

#[derive(Debug, Clone, Copy, Deserialize)]
enum ObjectTargetType {
    M,
    S,
    L,
}

impl ObjectTargetType {
    fn value(self) -> u8 {
        match self {
            Self::M => 0,
            Self::S => 1,
            Self::L => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, Deserialize)]
enum ObjectShadowSize {
    #[serde(rename = "NoShadow")]
    None,
    #[serde(rename = "SmallShadow")]
    Small,
    #[serde(rename = "MiddleShadow")]
    Middle,
    #[serde(rename = "LargeShadow")]
    Large,
    #[serde(rename = "SmallMovingShadow")]
    SmallMoving,
    #[serde(rename = "MiddleMovingShadow")]
    MiddleMoving,
    #[serde(rename = "LargeMovingShadow")]
    LargeMoving,
}

impl ObjectShadowSize {
    fn value(self) -> u8 {
        match self {
            Self::None => 0,
            Self::Small => 1,
            Self::Middle => 2,
            Self::Large => 3,
            Self::SmallMoving => 4,
            Self::MiddleMoving => 5,
            Self::LargeMoving => 6,
        }
    }
}

#[derive(Debug, Clone, Copy, Deserialize)]
enum ObjectForm {
    SoraRoxasDefault,
    ValorForm,
    WisdomForm,
    LimitForm,
    MasterForm,
    FinalForm,
    AntiForm,
    LionSora,
    AtlanticaSora,
    CarpetSora,
    RoxasDualWield,
    Default,
    CubeCardForm,
}

impl ObjectForm {
    fn value(self) -> u8 {
        match self {
            Self::SoraRoxasDefault => 0,
            Self::ValorForm => 1,
            Self::WisdomForm => 2,
            Self::LimitForm => 3,
            Self::MasterForm => 4,
            Self::FinalForm => 5,
            Self::AntiForm => 6,
            Self::LionSora => 7,
            Self::AtlanticaSora => 8,
            Self::CarpetSora => 9,
            Self::RoxasDualWield => 10,
            Self::Default => 11,
            Self::CubeCardForm => 12,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct ObjectEntryEdit {
    #[serde(default)]
    object_id: Option<u32>,
    #[serde(default)]
    object_type: Option<ObjectType>,
    #[serde(default)]
    object_subtype: Option<u8>,
    #[serde(default)]
    draw_priority: Option<u8>,
    #[serde(default)]
    weapon_joint: Option<u8>,
    #[serde(default)]
    model_name: Option<String>,
    #[serde(default)]
    animation_name: Option<String>,
    #[serde(default)]
    flags: Option<u16>,
    #[serde(default)]
    object_target_type: Option<ObjectTargetType>,
    #[serde(default)]
    neo_status: Option<u16>,
    #[serde(default)]
    neo_moveset: Option<u16>,
    #[serde(default)]
    weight: Option<f32>,
    #[serde(default)]
    spawn_limiter: Option<u8>,
    #[serde(default)]
    page: Option<u8>,
    #[serde(default)]
    object_shadow_size: Option<ObjectShadowSize>,
    #[serde(default)]
    object_form: Option<ObjectForm>,
    #[serde(default)]
    no_apdx: Option<bool>,
    #[serde(default)]
    scissoring: Option<bool>,
}

impl ObjectEntryEdit {
    fn changes_record(&self) -> bool {
        self.object_type.is_some()
            || self.object_subtype.is_some()
            || self.draw_priority.is_some()
            || self.weapon_joint.is_some()
            || self.model_name.is_some()
            || self.animation_name.is_some()
            || self.flags.is_some()
            || self.object_target_type.is_some()
            || self.neo_status.is_some()
            || self.neo_moveset.is_some()
            || self.weight.is_some()
            || self.spawn_limiter.is_some()
            || self.page.is_some()
            || self.object_shadow_size.is_some()
            || self.object_form.is_some()
            || self.no_apdx.is_some()
            || self.scissoring.is_some()
    }
}

struct ObjectEntryPatch(BTreeMap<u32, ObjectEntryEdit>);

impl<'de> Deserialize<'de> for ObjectEntryPatch {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct PatchVisitor;

        impl<'de> Visitor<'de> for PatchVisitor {
            type Value = ObjectEntryPatch;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a mapping from object ids to partial object records")
            }

            fn visit_map<M>(self, mut map: M) -> Result<Self::Value, M::Error>
            where
                M: MapAccess<'de>,
            {
                let mut edits = BTreeMap::new();
                while let Some((id, edit)) = map.next_entry::<u32, ObjectEntryEdit>()? {
                    if edits.len() >= MAX_PATCH_ENTRIES {
                        return Err(serde::de::Error::custom("too many object-entry edits"));
                    }
                    if edits.insert(id, edit).is_some() {
                        return Err(serde::de::Error::custom(format!(
                            "duplicate object id {id}"
                        )));
                    }
                }
                Ok(ObjectEntryPatch(edits))
            }
        }

        deserializer.deserialize_map(PatchVisitor)
    }
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum TreasureTypePatch {
    Number(u8),
    Name(String),
}

impl TreasureTypePatch {
    fn value(&self) -> Result<u8, ListPatchError> {
        match self {
            Self::Number(value) => Ok(*value),
            Self::Name(value) if value.eq_ignore_ascii_case("chest") => Ok(0),
            Self::Name(value) if value.eq_ignore_ascii_case("event") => Ok(1),
            Self::Name(value) => Err(ListPatchError::InvalidPatch(format!(
                "unknown treasure type {value}"
            ))),
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct TreasureEdit {
    #[serde(default, rename = "Id")]
    id: Option<u16>,
    #[serde(default)]
    item_id: Option<u16>,
    #[serde(default, rename = "Type")]
    treasure_type: Option<TreasureTypePatch>,
    #[serde(default, alias = "World")]
    world_id: Option<u8>,
    #[serde(default, alias = "Room")]
    room_index: Option<u8>,
    #[serde(default)]
    room_chest_index: Option<u8>,
    #[serde(default)]
    event_id: Option<i16>,
    #[serde(default)]
    overall_chest_index: Option<i16>,
}

impl TreasureEdit {
    fn is_empty(&self) -> bool {
        self.item_id.is_none()
            && self.treasure_type.is_none()
            && self.world_id.is_none()
            && self.room_index.is_none()
            && self.room_chest_index.is_none()
            && self.event_id.is_none()
            && self.overall_chest_index.is_none()
    }
}

struct TreasurePatch(BTreeMap<u16, TreasureEdit>);

impl<'de> Deserialize<'de> for TreasurePatch {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct PatchVisitor;

        impl<'de> Visitor<'de> for PatchVisitor {
            type Value = TreasurePatch;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a mapping from treasure ids to partial treasure records")
            }

            fn visit_map<M>(self, mut map: M) -> Result<Self::Value, M::Error>
            where
                M: MapAccess<'de>,
            {
                let mut edits = BTreeMap::new();
                while let Some((id, edit)) = map.next_entry::<u16, TreasureEdit>()? {
                    if edits.len() >= MAX_PATCH_ENTRIES {
                        return Err(serde::de::Error::custom("too many treasure edits"));
                    }
                    if edits.insert(id, edit).is_some() {
                        return Err(serde::de::Error::custom(format!(
                            "duplicate treasure id {id}"
                        )));
                    }
                }
                Ok(TreasurePatch(edits))
            }
        }

        deserializer.deserialize_map(PatchVisitor)
    }
}

fn cancelled(cancel: &impl Fn() -> bool) -> Result<(), ListPatchError> {
    if cancel() {
        Err(ListPatchError::Cancelled)
    } else {
        Ok(())
    }
}

fn write_u16(bytes: &mut [u8], offset: usize, value: u16) {
    bytes[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
}

fn write_u32(bytes: &mut [u8], offset: usize, value: u32) {
    bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

fn write_fixed_ascii(bytes: &mut [u8], offset: usize, value: &str) -> Result<(), ListPatchError> {
    if value.len() >= 32
        || !value
            .bytes()
            .all(|byte| byte == b' ' || byte.is_ascii_graphic())
    {
        return Err(ListPatchError::InvalidObjectPatch(
            "object names must be at most 31 printable ASCII bytes".into(),
        ));
    }
    bytes[offset..offset + 32].fill(0);
    bytes[offset..offset + value.len()].copy_from_slice(value.as_bytes());
    Ok(())
}

fn set_flag(flags: &mut u16, bit: u16, value: Option<bool>) {
    match value {
        Some(true) => *flags |= bit,
        Some(false) => *flags &= !bit,
        None => (),
    }
}

/// Applies a partial YAML patch to an existing, validated treasure table.
///
/// The original input is borrowed and never modified. Existing IDs are patched
/// in place. A missing ID is appended only when its edit repeats the same `Id`
/// explicitly, preventing misspelled map keys from silently creating records.
/// Existing order and untouched fields are preserved.
pub fn patch_treasure_table(
    original: &[u8],
    patch_yaml: &[u8],
    cancel: &impl Fn() -> bool,
) -> Result<Vec<u8>, ListPatchError> {
    cancelled(cancel)?;
    if original.len() > MAX_TABLE_BYTES {
        return Err(ListPatchError::TableTooLarge);
    }
    if patch_yaml.len() > MAX_PATCH_BYTES {
        return Err(ListPatchError::PatchTooLarge);
    }
    if original.len() < TREASURE_HEADER_BYTES {
        return Err(ListPatchError::InvalidTable("truncated header"));
    }
    if u16::from_le_bytes([original[0], original[1]]) != 3 {
        return Err(ListPatchError::InvalidTable("unexpected file type"));
    }
    let count = u16::from_le_bytes([original[2], original[3]]) as usize;
    let expected = count
        .checked_mul(TREASURE_ENTRY_BYTES)
        .and_then(|bytes| bytes.checked_add(TREASURE_HEADER_BYTES))
        .ok_or(ListPatchError::InvalidTable("length overflow"))?;
    if original.len() != expected {
        return Err(ListPatchError::InvalidTable("entry count or trailing data"));
    }

    let patch: TreasurePatch = serde_yaml_ng::from_slice(patch_yaml)
        .map_err(|error| ListPatchError::InvalidPatch(error.to_string()))?;
    if patch.0.is_empty() {
        return Err(ListPatchError::InvalidPatch(
            "at least one treasure edit is required".into(),
        ));
    }
    if let Some(id) = patch
        .0
        .iter()
        .find_map(|(id, edit)| edit.is_empty().then_some(*id))
    {
        return Err(ListPatchError::InvalidPatch(format!(
            "treasure id {id} does not change any field"
        )));
    }
    if let Some((id, declared)) = patch.0.iter().find_map(|(id, edit)| {
        edit.id
            .filter(|declared| declared != id)
            .map(|value| (*id, value))
    }) {
        return Err(ListPatchError::InvalidPatch(format!(
            "treasure id {id} does not match its Id field {declared}"
        )));
    }

    let mut offsets = BTreeMap::new();
    let mut ids = BTreeSet::new();
    for index in 0..count {
        cancelled(cancel)?;
        let offset = TREASURE_HEADER_BYTES + index * TREASURE_ENTRY_BYTES;
        let id = u16::from_le_bytes([original[offset], original[offset + 1]]);
        if !ids.insert(id) {
            return Err(ListPatchError::InvalidTable("duplicate treasure id"));
        }
        offsets.insert(id, offset);
    }
    let added_ids = patch
        .0
        .iter()
        .filter_map(|(id, edit)| (!offsets.contains_key(id)).then_some((*id, edit)))
        .map(|(id, edit)| {
            if edit.id == Some(id) {
                Ok(id)
            } else {
                Err(ListPatchError::MissingId(id))
            }
        })
        .collect::<Result<Vec<_>, _>>()?;
    let output_count = count
        .checked_add(added_ids.len())
        .ok_or(ListPatchError::TableTooLarge)?;
    if output_count > u16::MAX as usize {
        return Err(ListPatchError::TableTooLarge);
    }
    let output_len = output_count
        .checked_mul(TREASURE_ENTRY_BYTES)
        .and_then(|bytes| bytes.checked_add(TREASURE_HEADER_BYTES))
        .ok_or(ListPatchError::TableTooLarge)?;
    if output_len > MAX_TABLE_BYTES {
        return Err(ListPatchError::TableTooLarge);
    }

    let mut output = vec![0; output_len];
    output[..original.len()].copy_from_slice(original);
    write_u16(&mut output, 2, output_count as u16);
    let mut next = original.len();
    for id in added_ids {
        write_u16(&mut output, next, id);
        offsets.insert(id, next);
        next += TREASURE_ENTRY_BYTES;
    }
    for (id, edit) in patch.0 {
        cancelled(cancel)?;
        let offset = offsets[&id];
        if let Some(value) = edit.item_id {
            write_u16(&mut output, offset + 2, value);
        }
        if let Some(value) = edit.treasure_type {
            output[offset + 4] = value.value()?;
        }
        if let Some(value) = edit.world_id {
            output[offset + 5] = value;
        }
        if let Some(value) = edit.room_index {
            output[offset + 6] = value;
        }
        if let Some(value) = edit.room_chest_index {
            output[offset + 7] = value;
        }
        if let Some(value) = edit.event_id {
            output[offset + 8..offset + 10].copy_from_slice(&value.to_le_bytes());
        }
        if let Some(value) = edit.overall_chest_index {
            output[offset + 10..offset + 12].copy_from_slice(&value.to_le_bytes());
        }
    }
    cancelled(cancel)?;
    Ok(output)
}

/// Applies partial YAML edits to a validated KH2 object-entry table.
///
/// Existing records retain their order and undeclared bytes. New IDs are
/// appended in ascending order with zero defaults, then the table retains its
/// original opaque 16-byte alignment tail. The caller receives a new buffer
/// only after every input, identity, range, string and cancellation check
/// succeeds.
pub fn patch_object_entry_table(
    original: &[u8],
    patch_yaml: &[u8],
    cancel: &impl Fn() -> bool,
) -> Result<Vec<u8>, ListPatchError> {
    cancelled(cancel)?;
    if original.len() > MAX_TABLE_BYTES {
        return Err(ListPatchError::TableTooLarge);
    }
    if patch_yaml.len() > MAX_PATCH_BYTES {
        return Err(ListPatchError::PatchTooLarge);
    }
    if original.len() < OBJECT_HEADER_BYTES {
        return Err(ListPatchError::InvalidObjectTable("truncated header"));
    }
    if u32::from_le_bytes(original[..4].try_into().expect("fixed header")) != 3 {
        return Err(ListPatchError::InvalidObjectTable(
            "unexpected file version",
        ));
    }
    let count = u32::from_le_bytes(original[4..8].try_into().expect("fixed header")) as usize;
    let records_end = count
        .checked_mul(OBJECT_ENTRY_BYTES)
        .and_then(|bytes| bytes.checked_add(OBJECT_HEADER_BYTES))
        .ok_or(ListPatchError::InvalidObjectTable("length overflow"))?;
    let aligned_end = records_end
        .checked_add(15)
        .map(|value| value & !15)
        .ok_or(ListPatchError::InvalidObjectTable("length overflow"))?;
    if original.len() != aligned_end {
        return Err(ListPatchError::InvalidObjectTableLength {
            count,
            expected: aligned_end,
            actual: original.len(),
        });
    }
    let alignment_tail = &original[records_end..];

    let patch: ObjectEntryPatch = serde_yaml_ng::from_slice(patch_yaml)
        .map_err(|error| ListPatchError::InvalidObjectPatch(error.to_string()))?;
    if patch.0.is_empty() {
        return Err(ListPatchError::InvalidObjectPatch(
            "at least one object-entry edit is required".into(),
        ));
    }
    for (id, edit) in &patch.0 {
        if edit.object_id.is_some_and(|declared| declared != *id) {
            return Err(ListPatchError::InvalidObjectPatch(format!(
                "object id {id} does not match its ObjectId field"
            )));
        }
        if !edit.changes_record() {
            return Err(ListPatchError::InvalidObjectPatch(format!(
                "object id {id} does not change any field"
            )));
        }
        if edit.weight.is_some_and(|value| !value.is_finite()) {
            return Err(ListPatchError::InvalidObjectPatch(format!(
                "object id {id} has a non-finite weight"
            )));
        }
        for name in [&edit.model_name, &edit.animation_name]
            .into_iter()
            .flatten()
        {
            if name.len() >= 32
                || !name
                    .bytes()
                    .all(|byte| byte == b' ' || byte.is_ascii_graphic())
            {
                return Err(ListPatchError::InvalidObjectPatch(format!(
                    "object id {id} contains an invalid fixed name"
                )));
            }
        }
    }

    let mut offsets = BTreeMap::new();
    for index in 0..count {
        cancelled(cancel)?;
        let offset = OBJECT_HEADER_BYTES + index * OBJECT_ENTRY_BYTES;
        let id = u32::from_le_bytes(
            original[offset..offset + 4]
                .try_into()
                .expect("validated record"),
        );
        if offsets.insert(id, offset).is_some() {
            return Err(ListPatchError::InvalidObjectTable("duplicate object id"));
        }
    }

    let added_ids = patch
        .0
        .keys()
        .filter(|id| !offsets.contains_key(id))
        .copied()
        .collect::<Vec<_>>();
    let additions = added_ids.len();
    let output_count = count
        .checked_add(additions)
        .ok_or(ListPatchError::InvalidObjectTable("count overflow"))?;
    if output_count > u32::MAX as usize {
        return Err(ListPatchError::InvalidObjectTable("count overflow"));
    }
    let output_records_end = output_count
        .checked_mul(OBJECT_ENTRY_BYTES)
        .and_then(|bytes| bytes.checked_add(OBJECT_HEADER_BYTES))
        .ok_or(ListPatchError::TableTooLarge)?;
    let output_len = output_records_end
        .checked_add(15)
        .map(|value| value & !15)
        .ok_or(ListPatchError::TableTooLarge)?;
    if output_len > MAX_TABLE_BYTES {
        return Err(ListPatchError::TableTooLarge);
    }

    let mut output = vec![0; output_len];
    output[..records_end].copy_from_slice(&original[..records_end]);
    output[output_records_end..].copy_from_slice(alignment_tail);
    write_u32(&mut output, 4, output_count as u32);
    let mut next = records_end;
    for id in added_ids {
        write_u32(&mut output, next, id);
        offsets.insert(id, next);
        next += OBJECT_ENTRY_BYTES;
    }

    for (id, edit) in patch.0 {
        cancelled(cancel)?;
        let offset = offsets[&id];
        if let Some(value) = edit.object_type {
            output[offset + 4] = value.value();
        }
        if let Some(value) = edit.object_subtype {
            output[offset + 5] = value;
        }
        if let Some(value) = edit.draw_priority {
            output[offset + 6] = value;
        }
        if let Some(value) = edit.weapon_joint {
            output[offset + 7] = value;
        }
        if let Some(value) = edit.model_name {
            write_fixed_ascii(&mut output, offset + 8, &value)?;
        }
        if let Some(value) = edit.animation_name {
            write_fixed_ascii(&mut output, offset + 40, &value)?;
        }
        let mut flags = u16::from_le_bytes(
            output[offset + 72..offset + 74]
                .try_into()
                .expect("validated record"),
        );
        if let Some(value) = edit.flags {
            flags = value;
        }
        set_flag(&mut flags, 1 << 0, edit.no_apdx);
        set_flag(&mut flags, 1 << 4, edit.scissoring);
        write_u16(&mut output, offset + 72, flags);
        if let Some(value) = edit.object_target_type {
            output[offset + 74] = value.value();
        }
        if let Some(value) = edit.neo_status {
            write_u16(&mut output, offset + 76, value);
        }
        if let Some(value) = edit.neo_moveset {
            write_u16(&mut output, offset + 78, value);
        }
        if let Some(value) = edit.weight {
            output[offset + 80..offset + 84].copy_from_slice(&value.to_le_bytes());
        }
        if let Some(value) = edit.spawn_limiter {
            output[offset + 84] = value;
        }
        if let Some(value) = edit.page {
            output[offset + 85] = value;
        }
        if let Some(value) = edit.object_shadow_size {
            output[offset + 86] = value.value();
        }
        if let Some(value) = edit.object_form {
            output[offset + 87] = value.value();
        }
    }
    cancelled(cancel)?;
    Ok(output)
}

/// Applies complete declarative records to a validated KH2 localset table.
///
/// Existing records retain their order. New program IDs are appended in
/// ascending order so independent packages compose deterministically. The
/// input table remains untouched until the complete patch has been validated.
pub fn patch_local_set_table(
    original: &[u8],
    patch_yaml: &[u8],
    cancel: &impl Fn() -> bool,
) -> Result<Vec<u8>, ListPatchError> {
    cancelled(cancel)?;
    if original.len() > MAX_TABLE_BYTES {
        return Err(ListPatchError::TableTooLarge);
    }
    if patch_yaml.len() > MAX_PATCH_BYTES {
        return Err(ListPatchError::PatchTooLarge);
    }
    if original.len() < LOCAL_SET_HEADER_BYTES {
        return Err(ListPatchError::InvalidLocalSetTable("truncated header"));
    }
    if u32::from_le_bytes(original[..4].try_into().expect("fixed header")) != 1 {
        return Err(ListPatchError::InvalidLocalSetTable(
            "unexpected file version",
        ));
    }
    let count = u32::from_le_bytes(original[4..8].try_into().expect("fixed header")) as usize;
    let expected = count
        .checked_mul(LOCAL_SET_ENTRY_BYTES)
        .and_then(|bytes| bytes.checked_add(LOCAL_SET_HEADER_BYTES))
        .ok_or(ListPatchError::InvalidLocalSetTable("length overflow"))?;
    if original.len() != expected {
        return Err(ListPatchError::InvalidLocalSetTable(
            "entry count or trailing data",
        ));
    }

    let edits: Vec<LocalSetEdit> = serde_yaml_ng::from_slice(patch_yaml)
        .map_err(|error| ListPatchError::InvalidLocalSetPatch(error.to_string()))?;
    if edits.is_empty() {
        return Err(ListPatchError::InvalidLocalSetPatch(
            "at least one localset edit is required".into(),
        ));
    }
    if edits.len() > MAX_PATCH_ENTRIES {
        return Err(ListPatchError::InvalidLocalSetPatch(
            "too many localset edits".into(),
        ));
    }
    let mut patch = BTreeMap::new();
    for edit in edits {
        if patch.insert(edit.program_id, edit.map_number).is_some() {
            return Err(ListPatchError::InvalidLocalSetPatch(format!(
                "duplicate program id {}",
                edit.program_id
            )));
        }
    }

    let mut offsets = BTreeMap::new();
    for index in 0..count {
        cancelled(cancel)?;
        let offset = LOCAL_SET_HEADER_BYTES + index * LOCAL_SET_ENTRY_BYTES;
        let id = u16::from_le_bytes(
            original[offset..offset + 2]
                .try_into()
                .expect("validated record"),
        );
        if offsets.insert(id, offset).is_some() {
            return Err(ListPatchError::InvalidLocalSetTable("duplicate program id"));
        }
    }

    let added_ids = patch
        .keys()
        .filter(|id| !offsets.contains_key(id))
        .copied()
        .collect::<Vec<_>>();
    let output_count = count
        .checked_add(added_ids.len())
        .ok_or(ListPatchError::InvalidLocalSetTable("count overflow"))?;
    if output_count > u32::MAX as usize {
        return Err(ListPatchError::InvalidLocalSetTable("count overflow"));
    }
    let output_len = output_count
        .checked_mul(LOCAL_SET_ENTRY_BYTES)
        .and_then(|bytes| bytes.checked_add(LOCAL_SET_HEADER_BYTES))
        .ok_or(ListPatchError::TableTooLarge)?;
    if output_len > MAX_TABLE_BYTES {
        return Err(ListPatchError::TableTooLarge);
    }

    let mut output = vec![0; output_len];
    output[..original.len()].copy_from_slice(original);
    write_u32(&mut output, 4, output_count as u32);
    let mut next = original.len();
    for id in added_ids {
        write_u16(&mut output, next, id);
        offsets.insert(id, next);
        next += LOCAL_SET_ENTRY_BYTES;
    }
    for (id, map_number) in patch {
        cancelled(cancel)?;
        write_u16(&mut output, offsets[&id] + 2, map_number);
    }
    cancelled(cancel)?;
    Ok(output)
}

#[cfg(test)]
mod tests;
