use super::{
    ListPatchError, MAX_PATCH_BYTES, MAX_PATCH_ENTRIES, MAX_TABLE_BYTES, cancelled, write_u16,
};
use serde::de::{self, Visitor};
use serde::{Deserialize, Deserializer};
use std::collections::BTreeSet;
use std::fmt;

const HEADER_BYTES: usize = 8;
const ITEM_BYTES: usize = 24;
const STAT_BYTES: usize = 16;

#[derive(Debug, Clone, Copy)]
struct ItemType(u8);

impl<'de> Deserialize<'de> for ItemType {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct ItemTypeVisitor;

        impl Visitor<'_> for ItemTypeVisitor {
            type Value = ItemType;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter
                    .write_str("a documented KH2 item category name or an integer from 0 to 23")
            }

            fn visit_u64<E>(self, value: u64) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                u8::try_from(value)
                    .ok()
                    .filter(|value| *value <= 23)
                    .map(ItemType)
                    .ok_or_else(|| E::custom("item category must be between 0 and 23"))
            }

            fn visit_i64<E>(self, value: i64) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                u64::try_from(value)
                    .map_err(|_| E::custom("item category cannot be negative"))
                    .and_then(|value| self.visit_u64(value))
            }

            fn visit_str<E>(self, value: &str) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                let normalized = value
                    .chars()
                    .filter(|character| character.is_ascii_alphanumeric())
                    .flat_map(char::to_lowercase)
                    .collect::<String>();
                let value = match normalized.as_str() {
                    "consumable" | "equippableconsumable" | "consumableequippable" => 0,
                    "boost" | "menuconsumable" | "consumablemenu" => 1,
                    "keyblade" => 2,
                    "staff" => 3,
                    "shield" => 4,
                    "pingweapon" => 5,
                    "auronweapon" => 6,
                    "beastweapon" => 7,
                    "jackweapon" => 8,
                    "dummyweapon" => 9,
                    "rikuweapon" => 10,
                    "simbaweapon" => 11,
                    "sparrowweapon" | "jacksparrowweapon" => 12,
                    "tronweapon" => 13,
                    "armor" => 14,
                    "accessory" => 15,
                    "synthesis" => 16,
                    "recipe" | "mogurirecipe" => 17,
                    "magic" => 18,
                    "ability" => 19,
                    "summon" => 20,
                    "form" => 21,
                    "map" => 22,
                    "report" => 23,
                    _ => return Err(E::custom(format!("unsupported item category {value:?}"))),
                };
                Ok(ItemType(value))
            }
        }

        deserializer.deserialize_any(ItemTypeVisitor)
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct ItemPatch {
    id: u16,
    #[serde(default, rename = "Type")]
    item_type: Option<ItemType>,
    #[serde(default)]
    flag0: Option<u8>,
    #[serde(default)]
    flag1: Option<u8>,
    #[serde(default)]
    rank: Option<u8>,
    #[serde(default)]
    stat_entry: Option<u16>,
    #[serde(default)]
    name: Option<u16>,
    #[serde(default)]
    description: Option<u16>,
    #[serde(default)]
    shop_buy: Option<u16>,
    #[serde(default)]
    shop_sell: Option<u16>,
    #[serde(default)]
    command: Option<u16>,
    #[serde(default)]
    slot: Option<u16>,
    #[serde(default)]
    picture: Option<u16>,
    #[serde(default)]
    icon1: Option<u8>,
    #[serde(default)]
    icon2: Option<u8>,
    #[serde(default)]
    insert_before: Option<u16>,
    #[serde(default)]
    insert_after: Option<u16>,
}

impl ItemPatch {
    fn changes_record(&self) -> bool {
        self.item_type.is_some()
            || self.flag0.is_some()
            || self.flag1.is_some()
            || self.rank.is_some()
            || self.stat_entry.is_some()
            || self.name.is_some()
            || self.description.is_some()
            || self.shop_buy.is_some()
            || self.shop_sell.is_some()
            || self.command.is_some()
            || self.slot.is_some()
            || self.picture.is_some()
            || self.icon1.is_some()
            || self.icon2.is_some()
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct StatPatch {
    id: u16,
    #[serde(default)]
    ability: Option<u16>,
    #[serde(default)]
    attack: Option<u8>,
    #[serde(default)]
    magic: Option<u8>,
    #[serde(default)]
    defense: Option<u8>,
    #[serde(default)]
    ability_points: Option<u8>,
    #[serde(default)]
    unknown08: Option<u8>,
    #[serde(default)]
    fire_resistance: Option<u8>,
    #[serde(default)]
    ice_resistance: Option<u8>,
    #[serde(default)]
    lightning_resistance: Option<u8>,
    #[serde(default)]
    dark_resistance: Option<u8>,
    #[serde(default)]
    unknown0d: Option<u8>,
    #[serde(default)]
    general_resistance: Option<u8>,
    #[serde(default)]
    unknown: Option<u8>,
}

impl StatPatch {
    fn changes_record(&self) -> bool {
        self.ability.is_some()
            || self.attack.is_some()
            || self.magic.is_some()
            || self.defense.is_some()
            || self.ability_points.is_some()
            || self.unknown08.is_some()
            || self.fire_resistance.is_some()
            || self.ice_resistance.is_some()
            || self.lightning_resistance.is_some()
            || self.dark_resistance.is_some()
            || self.unknown0d.is_some()
            || self.general_resistance.is_some()
            || self.unknown.is_some()
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct Document {
    #[serde(default)]
    items: Vec<ItemPatch>,
    #[serde(default)]
    stats: Vec<StatPatch>,
}

fn parse_count(bytes: &[u8], offset: usize, version: u32) -> Result<usize, ListPatchError> {
    if bytes.len() < offset + HEADER_BYTES {
        return Err(ListPatchError::InvalidItemTable("truncated table header"));
    }
    if u32::from_le_bytes(bytes[offset..offset + 4].try_into().expect("fixed header")) != version {
        return Err(ListPatchError::InvalidItemTable("unexpected table version"));
    }
    Ok(u32::from_le_bytes(
        bytes[offset + 4..offset + 8]
            .try_into()
            .expect("fixed header"),
    ) as usize)
}

fn checked_end(offset: usize, count: usize, size: usize) -> Result<usize, ListPatchError> {
    count
        .checked_mul(size)
        .and_then(|bytes| offset.checked_add(HEADER_BYTES)?.checked_add(bytes))
        .ok_or(ListPatchError::InvalidItemTable("length overflow"))
}

fn apply_item(record: &mut [u8; ITEM_BYTES], edit: &ItemPatch) {
    if let Some(value) = edit.item_type {
        record[2] = value.0;
    }
    if let Some(value) = edit.flag0 {
        record[3] = value;
    }
    if let Some(value) = edit.flag1 {
        record[4] = value;
    }
    if let Some(value) = edit.rank {
        record[5] = value;
    }
    for (offset, value) in [
        (6, edit.stat_entry),
        (8, edit.name),
        (10, edit.description),
        (12, edit.shop_buy),
        (14, edit.shop_sell),
        (16, edit.command),
        (18, edit.slot),
        (20, edit.picture),
    ] {
        if let Some(value) = value {
            write_u16(record, offset, value);
        }
    }
    if let Some(value) = edit.icon1 {
        record[22] = value;
    }
    if let Some(value) = edit.icon2 {
        record[23] = value;
    }
}

fn apply_stat(record: &mut [u8; STAT_BYTES], edit: &StatPatch) {
    if let Some(value) = edit.ability {
        write_u16(record, 2, value);
    }
    for (offset, value) in [
        (4, edit.attack),
        (5, edit.magic),
        (6, edit.defense),
        (7, edit.ability_points),
        (8, edit.unknown08),
        (9, edit.fire_resistance),
        (10, edit.ice_resistance),
        (11, edit.lightning_resistance),
        (12, edit.dark_resistance),
        (13, edit.unknown0d),
        (14, edit.general_resistance),
        (15, edit.unknown),
    ] {
        if let Some(value) = value {
            record[offset] = value;
        }
    }
}

/// Applies a bounded declarative patch to the two concatenated KH2 item tables.
///
/// Existing records retain their order and undeclared bytes. New item records
/// follow explicit insertion anchors or append in source order. New statistics
/// append in source order. The original input is never modified.
pub fn patch_item_table(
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
    let item_count = parse_count(original, 0, 6)?;
    let status_offset = checked_end(0, item_count, ITEM_BYTES)?;
    let stat_count = parse_count(original, status_offset, 0)?;
    let expected = checked_end(status_offset, stat_count, STAT_BYTES)?;
    if expected != original.len() {
        return Err(ListPatchError::InvalidItemTable(
            "entry counts or trailing data",
        ));
    }

    let document: Document = serde_yaml_ng::from_slice(patch_yaml)
        .map_err(|error| ListPatchError::InvalidItemPatch(error.to_string()))?;
    if document.items.is_empty() && document.stats.is_empty() {
        return Err(ListPatchError::InvalidItemPatch(
            "at least one item or statistic edit is required".into(),
        ));
    }
    if document.items.len().saturating_add(document.stats.len()) > MAX_PATCH_ENTRIES {
        return Err(ListPatchError::InvalidItemPatch(
            "too many item and statistic edits".into(),
        ));
    }

    let mut patch_item_ids = BTreeSet::new();
    for edit in &document.items {
        if !patch_item_ids.insert(edit.id) {
            return Err(ListPatchError::InvalidItemPatch(format!(
                "duplicate item id {}",
                edit.id
            )));
        }
        if edit.insert_before.is_some() && edit.insert_after.is_some() {
            return Err(ListPatchError::InvalidItemPatch(format!(
                "item id {} declares both insertion anchors",
                edit.id
            )));
        }
        if !edit.changes_record() {
            return Err(ListPatchError::InvalidItemPatch(format!(
                "item id {} does not change any field",
                edit.id
            )));
        }
    }
    let mut patch_stat_ids = BTreeSet::new();
    for edit in &document.stats {
        if !patch_stat_ids.insert(edit.id) {
            return Err(ListPatchError::InvalidItemPatch(format!(
                "duplicate statistic id {}",
                edit.id
            )));
        }
        if !edit.changes_record() {
            return Err(ListPatchError::InvalidItemPatch(format!(
                "statistic id {} does not change any field",
                edit.id
            )));
        }
    }

    let mut items = Vec::<[u8; ITEM_BYTES]>::with_capacity(item_count + document.items.len());
    let mut base_item_ids = BTreeSet::new();
    for record in original[HEADER_BYTES..status_offset]
        .as_chunks::<ITEM_BYTES>()
        .0
    {
        cancelled(cancel)?;
        let record = *record;
        let id = u16::from_le_bytes(record[..2].try_into().expect("fixed id"));
        if !base_item_ids.insert(id) {
            return Err(ListPatchError::InvalidItemTable("duplicate item id"));
        }
        if record[2] > 23 {
            return Err(ListPatchError::InvalidItemTable("unknown item category"));
        }
        items.push(record);
    }

    for edit in &document.items {
        cancelled(cancel)?;
        if let Some(position) = items.iter().position(|record| {
            u16::from_le_bytes(record[..2].try_into().expect("fixed id")) == edit.id
        }) {
            if edit.insert_before.is_some() || edit.insert_after.is_some() {
                return Err(ListPatchError::InvalidItemPatch(format!(
                    "existing item id {} cannot declare an insertion anchor",
                    edit.id
                )));
            }
            apply_item(&mut items[position], edit);
            continue;
        }
        if edit.item_type.is_none() {
            return Err(ListPatchError::InvalidItemPatch(format!(
                "new item id {} requires Type",
                edit.id
            )));
        }
        let mut record = [0; ITEM_BYTES];
        write_u16(&mut record, 0, edit.id);
        apply_item(&mut record, edit);
        let position = if let Some(anchor) = edit.insert_before {
            items
                .iter()
                .position(|record| {
                    u16::from_le_bytes(record[..2].try_into().expect("fixed id")) == anchor
                })
                .ok_or_else(|| {
                    ListPatchError::InvalidItemPatch(format!(
                        "item id {} has a missing InsertBefore anchor {anchor}",
                        edit.id
                    ))
                })?
        } else if let Some(anchor) = edit.insert_after {
            items
                .iter()
                .position(|record| {
                    u16::from_le_bytes(record[..2].try_into().expect("fixed id")) == anchor
                })
                .map(|position| position + 1)
                .ok_or_else(|| {
                    ListPatchError::InvalidItemPatch(format!(
                        "item id {} has a missing InsertAfter anchor {anchor}",
                        edit.id
                    ))
                })?
        } else {
            items.len()
        };
        items.insert(position, record);
    }

    let mut stats = Vec::<[u8; STAT_BYTES]>::with_capacity(stat_count + document.stats.len());
    let mut base_stat_ids = BTreeSet::new();
    for record in original[status_offset + HEADER_BYTES..]
        .as_chunks::<STAT_BYTES>()
        .0
    {
        cancelled(cancel)?;
        let record = *record;
        let id = u16::from_le_bytes(record[..2].try_into().expect("fixed id"));
        if !base_stat_ids.insert(id) {
            return Err(ListPatchError::InvalidItemTable("duplicate statistic id"));
        }
        stats.push(record);
    }
    for edit in &document.stats {
        cancelled(cancel)?;
        if let Some(record) = stats
            .iter_mut()
            .find(|record| u16::from_le_bytes(record[..2].try_into().expect("fixed id")) == edit.id)
        {
            apply_stat(record, edit);
        } else {
            let mut record = [0; STAT_BYTES];
            write_u16(&mut record, 0, edit.id);
            apply_stat(&mut record, edit);
            stats.push(record);
        }
    }

    let output_len = HEADER_BYTES
        .checked_add(
            items
                .len()
                .checked_mul(ITEM_BYTES)
                .ok_or(ListPatchError::TableTooLarge)?,
        )
        .and_then(|length| length.checked_add(HEADER_BYTES))
        .and_then(|length| length.checked_add(stats.len().checked_mul(STAT_BYTES)?))
        .ok_or(ListPatchError::TableTooLarge)?;
    if output_len > MAX_TABLE_BYTES
        || items.len() > u32::MAX as usize
        || stats.len() > u32::MAX as usize
    {
        return Err(ListPatchError::TableTooLarge);
    }
    let mut output = Vec::with_capacity(output_len);
    output.extend_from_slice(&6_u32.to_le_bytes());
    output.extend_from_slice(&(items.len() as u32).to_le_bytes());
    for record in items {
        output.extend_from_slice(&record);
    }
    output.extend_from_slice(&0_u32.to_le_bytes());
    output.extend_from_slice(&(stats.len() as u32).to_le_bytes());
    for record in stats {
        output.extend_from_slice(&record);
    }
    cancelled(cancel)?;
    Ok(output)
}
