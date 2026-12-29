//! The items of the game and what they improve.

use serde::de::{self, Visitor};
use serde::{Deserialize, Deserializer};
use std::collections::BTreeSet;
use std::fmt;

use crate::bytes::{cancelled, put, read_u16, read_u32, write_u16};
use crate::error::ListPatchError;
use crate::limits::MAX_TABLE_BYTES;
use crate::names::named_values;
use crate::patch::{check_edit_count, check_sizes, read_yaml};
use crate::records::fields;

const HEADER_BYTES: usize = 8;
const ITEM_BYTES: usize = 24;
const STAT_BYTES: usize = 16;

named_values! {
    rank: ["C", "B", "A", "S"],
}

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
    #[serde(rename = "Type")]
    item_type: Option<ItemType>,
    flag0: Option<u8>,
    flag1: Option<u8>,
    #[serde(default, deserialize_with = "rank")]
    rank: Option<u8>,
    stat_entry: Option<u16>,
    name: Option<u16>,
    description: Option<u16>,
    shop_buy: Option<u16>,
    shop_sell: Option<u16>,
    command: Option<u16>,
    slot: Option<u16>,
    picture: Option<u16>,
    icon1: Option<u8>,
    icon2: Option<u8>,
    insert_before: Option<u16>,
    insert_after: Option<u16>,
}

fields!(ItemPatch {
    flag0: 3,
    flag1: 4,
    rank: 5,
    stat_entry: 6,
    name: 8,
    description: 10,
    shop_buy: 12,
    shop_sell: 14,
    command: 16,
    slot: 18,
    picture: 20,
    icon1: 22,
    icon2: 23,
});

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct StatPatch {
    id: u16,
    ability: Option<u16>,
    attack: Option<u8>,
    magic: Option<u8>,
    defense: Option<u8>,
    ability_points: Option<u8>,
    unknown08: Option<u8>,
    fire_resistance: Option<u8>,
    ice_resistance: Option<u8>,
    lightning_resistance: Option<u8>,
    dark_resistance: Option<u8>,
    unknown0d: Option<u8>,
    general_resistance: Option<u8>,
    unknown: Option<u8>,
}

fields!(StatPatch {
    ability: 2,
    attack: 4,
    magic: 5,
    defense: 6,
    ability_points: 7,
    unknown08: 8,
    fire_resistance: 9,
    ice_resistance: 10,
    lightning_resistance: 11,
    dark_resistance: 12,
    unknown0d: 13,
    general_resistance: 14,
    unknown: 15,
});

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
    if read_u32(bytes, offset) != version {
        return Err(ListPatchError::InvalidItemTable("unexpected table version"));
    }
    Ok(read_u32(bytes, offset + 4) as usize)
}

fn checked_end(offset: usize, count: usize, size: usize) -> Result<usize, ListPatchError> {
    count
        .checked_mul(size)
        .and_then(|bytes| offset.checked_add(HEADER_BYTES)?.checked_add(bytes))
        .ok_or(ListPatchError::InvalidItemTable("length overflow"))
}

type Item = [u8; ITEM_BYTES];
type Stat = [u8; STAT_BYTES];

fn check_items(edits: &[ItemPatch]) -> Result<(), String> {
    let mut ids = BTreeSet::new();
    for edit in edits {
        let id = edit.id;
        if !ids.insert(id) {
            return Err(format!("duplicate item id {id}"));
        }
        if edit.insert_before.is_some() && edit.insert_after.is_some() {
            return Err(format!("item id {id} declares both insertion anchors"));
        }
        if !edit.declares_any() && edit.item_type.is_none() {
            return Err(format!("item id {id} does not change any field"));
        }
    }
    Ok(())
}

fn check_stats(edits: &[StatPatch]) -> Result<(), String> {
    let mut ids = BTreeSet::new();
    for StatPatch { id, .. } in edits {
        if !ids.insert(id) {
            return Err(format!("duplicate statistic id {id}"));
        }
    }
    match edits.iter().find(|edit| !edit.declares_any()) {
        Some(edit) => Err(format!(
            "statistic id {} does not change any field",
            edit.id
        )),
        None => Ok(()),
    }
}

fn position<const N: usize>(records: &[[u8; N]], id: u16) -> Option<usize> {
    records.iter().position(|record| read_u16(record, 0) == id)
}

/// A new item goes where its anchor says, or at the end.
fn edit_item(items: &mut Vec<Item>, edit: &ItemPatch) -> Result<(), String> {
    let id = edit.id;
    let has_anchor = edit.insert_before.is_some() || edit.insert_after.is_some();
    let index = match position(items, id) {
        Some(_) if has_anchor => {
            return Err(format!(
                "existing item id {id} cannot declare an insertion anchor"
            ));
        }
        Some(index) => index,
        None if edit.item_type.is_none() => return Err(format!("new item id {id} requires Type")),
        None => {
            let anchor = |anchor: u16| {
                position(items, anchor)
                    .ok_or_else(|| format!("item id {id} has a missing anchor {anchor}"))
            };
            let index = match (edit.insert_before, edit.insert_after) {
                (Some(before), _) => anchor(before)?,
                (_, Some(after)) => anchor(after)? + 1,
                _ => items.len(),
            };
            let mut record = [0; ITEM_BYTES];
            write_u16(&mut record, 0, id);
            items.insert(index, record);
            index
        }
    };
    edit.write_fields(&mut items[index]);
    put(&mut items[index], 2, edit.item_type.map(|kind| kind.0));
    Ok(())
}

fn edit_stat(stats: &mut Vec<Stat>, edit: &StatPatch) {
    let index = position(stats, edit.id).unwrap_or_else(|| {
        let mut record = [0; STAT_BYTES];
        write_u16(&mut record, 0, edit.id);
        stats.push(record);
        stats.len() - 1
    });
    edit.write_fields(&mut stats[index]);
}

fn read_tables(original: &[u8]) -> Result<(Vec<Item>, Vec<Stat>), ListPatchError> {
    let items_end = checked_end(0, parse_count(original, 0, 6)?, ITEM_BYTES)?;
    let stat_count = parse_count(original, items_end, 0)?;
    if checked_end(items_end, stat_count, STAT_BYTES)? != original.len() {
        return Err(ListPatchError::InvalidItemTable(
            "entry counts or trailing data",
        ));
    }
    let items = original[HEADER_BYTES..items_end].as_chunks().0.to_vec();
    let stats = original[items_end + HEADER_BYTES..].as_chunks().0.to_vec();
    if has_repeated_id(&items) {
        return Err(ListPatchError::InvalidItemTable("duplicate item id"));
    }
    if has_repeated_id(&stats) {
        return Err(ListPatchError::InvalidItemTable("duplicate statistic id"));
    }
    if items.iter().any(|item: &Item| item[2] > 23) {
        return Err(ListPatchError::InvalidItemTable("unknown item category"));
    }
    Ok((items, stats))
}

fn has_repeated_id<const N: usize>(records: &[[u8; N]]) -> bool {
    let mut ids = BTreeSet::new();
    !records.iter().all(|record| ids.insert(read_u16(record, 0)))
}

fn write_tables(items: &[Item], stats: &[Stat]) -> Vec<u8> {
    let mut output = Vec::new();
    output.extend(6_u32.to_le_bytes());
    output.extend((items.len() as u32).to_le_bytes());
    output.extend(items.as_flattened());
    output.extend(0_u32.to_le_bytes());
    output.extend((stats.len() as u32).to_le_bytes());
    output.extend(stats.as_flattened());
    output
}

/// Changes the items and their statistics, which are two tables in the same file.
pub fn patch_item_table(
    original: &[u8],
    patch_yaml: &[u8],
    cancel: &impl Fn() -> bool,
) -> Result<Vec<u8>, ListPatchError> {
    const BAD_PATCH: fn(String) -> ListPatchError = ListPatchError::InvalidItemPatch;
    check_sizes(original, patch_yaml, cancel)?;
    let (mut items, mut stats) = read_tables(original)?;
    let document: Document = read_yaml(patch_yaml, BAD_PATCH)?;
    let count = document.items.len() + document.stats.len();
    check_edit_count(count, "item or statistic", BAD_PATCH)?;
    check_items(&document.items).map_err(BAD_PATCH)?;
    check_stats(&document.stats).map_err(BAD_PATCH)?;
    for edit in &document.items {
        cancelled(cancel)?;
        edit_item(&mut items, edit).map_err(BAD_PATCH)?;
    }
    for edit in &document.stats {
        cancelled(cancel)?;
        edit_stat(&mut stats, edit);
    }
    let output = write_tables(&items, &stats);
    if output.len() > MAX_TABLE_BYTES {
        return Err(ListPatchError::TableTooLarge);
    }
    cancelled(cancel)?;
    Ok(output)
}
