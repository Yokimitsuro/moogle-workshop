//! The shops and what they sell.

use serde::Deserialize;
use std::collections::BTreeSet;

use crate::bytes::{cancelled, read_u16, read_u32, write_u16, write_u32};
use crate::error::ListPatchError;
use crate::limits::MAX_TABLE_BYTES;
use crate::patch::{check_edit_count, check_sizes, read_yaml};

const HEADER_BYTES: usize = 16;
const SHOP_BYTES: usize = 24;
const INVENTORY_BYTES: usize = 8;
const PRODUCT_BYTES: usize = 2;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct ShopEdit {
    command_argument: u16,
    unlock_menu_flag: u16,
    #[serde(rename = "NameID")]
    name_id: u16,
    #[serde(rename = "ShopKeeperEntityID")]
    shop_keeper_entity_id: u16,
    pos_x: i16,
    pos_y: i16,
    pos_z: i16,
    extra_inventory_bit_mask: u8,
    #[serde(rename = "SoundID")]
    sound_id: u8,
    inventory_count: u16,
    #[serde(rename = "ShopID")]
    shop_id: u8,
    unk19: u8,
    inventory_start_index: u16,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct InventoryEdit {
    inventory_index: u16,
    #[serde(rename = "UnlockEventID")]
    unlock_event_id: u16,
    product_count: u16,
    product_start_index: u16,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct ProductEdit {
    product_index: u16,
    #[serde(rename = "ItemID")]
    item_id: u16,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct Document {
    #[serde(default)]
    shop_entry_helpers: Vec<ShopEdit>,
    #[serde(default)]
    inventory_entry_helpers: Vec<InventoryEdit>,
    #[serde(default)]
    product_entry_helpers: Vec<ProductEdit>,
    #[serde(default)]
    valid_product_entry_helpers: Vec<ProductEdit>,
}

#[derive(Debug)]
struct Parsed {
    shops: Vec<[u8; SHOP_BYTES]>,
    inventories: Vec<[u8; INVENTORY_BYTES]>,
    products: Vec<u16>,
    valid_products: Vec<u16>,
    padding: Vec<u8>,
}

fn checked_region_end(start: usize, count: usize, width: usize) -> Result<usize, ListPatchError> {
    count
        .checked_mul(width)
        .and_then(|length| start.checked_add(length))
        .ok_or(ListPatchError::InvalidShopTable("length overflow"))
}

fn parse_original(original: &[u8], cancel: &impl Fn() -> bool) -> Result<Parsed, ListPatchError> {
    if original.len() < HEADER_BYTES {
        return Err(ListPatchError::InvalidShopTable("truncated header"));
    }
    if &original[..4] != b"TZSH" {
        return Err(ListPatchError::InvalidShopTable("unexpected file id"));
    }
    if read_u16(original, 4) != 7 {
        return Err(ListPatchError::InvalidShopTable("unexpected file type"));
    }
    let shop_count = read_u16(original, 6) as usize;
    let inventory_count = read_u16(original, 8) as usize;
    let product_count = read_u16(original, 10) as usize;
    let valid_offset = read_u32(original, 12) as usize;

    let shops_end = checked_region_end(HEADER_BYTES, shop_count, SHOP_BYTES)?;
    let inventories_end = checked_region_end(shops_end, inventory_count, INVENTORY_BYTES)?;
    let products_end = checked_region_end(inventories_end, product_count, PRODUCT_BYTES)?;
    if products_end > valid_offset || valid_offset > original.len() {
        return Err(ListPatchError::InvalidShopTable(
            "invalid valid-item offset",
        ));
    }
    if !(original.len() - valid_offset).is_multiple_of(PRODUCT_BYTES) {
        return Err(ListPatchError::InvalidShopTable(
            "truncated valid-item table",
        ));
    }

    let mut shops = Vec::with_capacity(shop_count);
    let mut shop_ids = BTreeSet::new();
    for record in original[HEADER_BYTES..shops_end]
        .as_chunks::<SHOP_BYTES>()
        .0
    {
        cancelled(cancel)?;
        if !shop_ids.insert(record[18]) {
            return Err(ListPatchError::InvalidShopTable("duplicate shop id"));
        }
        shops.push(*record);
    }
    let inventories = original[shops_end..inventories_end]
        .as_chunks::<INVENTORY_BYTES>()
        .0
        .to_vec();
    let products = original[inventories_end..products_end]
        .as_chunks::<PRODUCT_BYTES>()
        .0
        .iter()
        .map(|record| u16::from_le_bytes(*record))
        .collect();
    let valid_products = original[valid_offset..]
        .as_chunks::<PRODUCT_BYTES>()
        .0
        .iter()
        .map(|record| u16::from_le_bytes(*record))
        .collect();
    Ok(Parsed {
        shops,
        inventories,
        products,
        valid_products,
        padding: original[products_end..valid_offset].to_vec(),
    })
}

fn patch_indexed<T>(
    records: &mut Vec<T>,
    index: usize,
    value: T,
    label: &str,
) -> Result<(), ListPatchError> {
    if index < records.len() {
        records[index] = value;
    } else if index == records.len() {
        records.push(value);
    } else {
        return Err(ListPatchError::InvalidShopPatch(format!(
            "{label} index {index} is not sequential"
        )));
    }
    Ok(())
}

fn validate_references(parsed: &Parsed) -> Result<(), ListPatchError> {
    let valid = parsed
        .valid_products
        .iter()
        .copied()
        .collect::<BTreeSet<_>>();
    if valid.len() != parsed.valid_products.len() {
        return Err(ListPatchError::InvalidShopPatch(
            "duplicate valid product item id".into(),
        ));
    }
    for record in &parsed.shops {
        let count = read_u16(record, 16) as usize;
        let start = read_u16(record, 20) as usize;
        if start
            .checked_add(count)
            .is_none_or(|end| end > parsed.inventories.len())
        {
            return Err(ListPatchError::InvalidShopPatch(format!(
                "shop {} selects inventories outside the table",
                record[18]
            )));
        }
    }
    for (index, record) in parsed.inventories.iter().enumerate() {
        let count = read_u16(record, 2) as usize;
        let start = read_u16(record, 4) as usize;
        let Some(end) = start.checked_add(count) else {
            return Err(ListPatchError::InvalidShopPatch(format!(
                "inventory {index} product range overflows"
            )));
        };
        if end > parsed.products.len() {
            return Err(ListPatchError::InvalidShopPatch(format!(
                "inventory {index} selects products outside the table"
            )));
        }
        if let Some(item_id) = parsed.products[start..end]
            .iter()
            .find(|item_id| !valid.contains(item_id))
        {
            return Err(ListPatchError::InvalidShopPatch(format!(
                "inventory {index} references item {item_id} missing from the valid-product table"
            )));
        }
    }
    Ok(())
}

impl Parsed {
    /// The last two bytes of a shop are not known, so they stay as they are.
    fn edit_shop(&mut self, edit: &ShopEdit) {
        let mut record = [0_u8; SHOP_BYTES];
        for (offset, value) in [
            (0, edit.command_argument),
            (2, edit.unlock_menu_flag),
            (4, edit.name_id),
            (6, edit.shop_keeper_entity_id),
            (8, edit.pos_x as u16),
            (10, edit.pos_y as u16),
            (12, edit.pos_z as u16),
            (16, edit.inventory_count),
            (20, edit.inventory_start_index),
        ] {
            write_u16(&mut record, offset, value);
        }
        record[14] = edit.extra_inventory_bit_mask;
        record[15] = edit.sound_id;
        record[18] = edit.shop_id;
        record[19] = edit.unk19;
        match self.shops.iter_mut().find(|shop| shop[18] == edit.shop_id) {
            Some(shop) => shop[..22].copy_from_slice(&record[..22]),
            None => self.shops.push(record),
        }
    }

    fn edit_inventory(&mut self, edit: &InventoryEdit) -> Result<(), ListPatchError> {
        let index = usize::from(edit.inventory_index);
        let mut record = self.inventories.get(index).copied().unwrap_or_default();
        write_u16(&mut record, 0, edit.unlock_event_id);
        write_u16(&mut record, 2, edit.product_count);
        write_u16(&mut record, 4, edit.product_start_index);
        patch_indexed(&mut self.inventories, index, record, "inventory")
    }

    fn write(&self) -> Result<Vec<u8>, ListPatchError> {
        let too_large = |_| ListPatchError::TableTooLarge;
        let mut output = Vec::new();
        output.extend(b"TZSH");
        output.extend(7_u16.to_le_bytes());
        for count in [
            self.shops.len(),
            self.inventories.len(),
            self.products.len(),
        ] {
            output.extend(u16::try_from(count).map_err(too_large)?.to_le_bytes());
        }
        output.extend(0_u32.to_le_bytes());
        output.extend(self.shops.as_flattened());
        output.extend(self.inventories.as_flattened());
        output.extend(self.products.iter().flat_map(|item| item.to_le_bytes()));
        output.extend(&self.padding);
        let valid_offset = u32::try_from(output.len()).map_err(too_large)?;
        write_u32(&mut output, 12, valid_offset);
        output.extend(
            self.valid_products
                .iter()
                .flat_map(|item| item.to_le_bytes()),
        );
        if output.len() > MAX_TABLE_BYTES {
            return Err(ListPatchError::TableTooLarge);
        }
        Ok(output)
    }
}

fn check_unique(ids: impl IntoIterator<Item = u16>, label: &str) -> Result<(), ListPatchError> {
    let mut seen = BTreeSet::new();
    match ids.into_iter().find(|id| !seen.insert(*id)) {
        Some(id) => Err(ListPatchError::InvalidShopPatch(format!(
            "duplicate {label} {id}"
        ))),
        None => Ok(()),
    }
}

/// Changes the shops, their inventories and their products.
///
/// Shops are chosen by `ShopID` and the rest by position. Every product must also be in the
/// list of valid products.
pub fn patch_shop_table(
    original: &[u8],
    patch_yaml: &[u8],
    cancel: &impl Fn() -> bool,
) -> Result<Vec<u8>, ListPatchError> {
    check_sizes(original, patch_yaml, cancel)?;
    let mut parsed = parse_original(original, cancel)?;
    let document: Document = read_yaml(patch_yaml, ListPatchError::InvalidShopPatch)?;
    let shops = &document.shop_entry_helpers;
    let inventories = &document.inventory_entry_helpers;
    let products = &document.product_entry_helpers;
    let valid_products = &document.valid_product_entry_helpers;
    let count = shops.len() + inventories.len() + products.len() + valid_products.len();
    check_edit_count(count, "shop", ListPatchError::InvalidShopPatch)?;
    check_unique(shops.iter().map(|edit| edit.shop_id.into()), "shop id")?;
    check_unique(
        inventories.iter().map(|edit| edit.inventory_index),
        "inventory index",
    )?;
    for edit in shops {
        cancelled(cancel)?;
        parsed.edit_shop(edit);
    }
    for edit in inventories {
        cancelled(cancel)?;
        parsed.edit_inventory(edit)?;
    }
    for (records, edits, label) in [
        (&mut parsed.products, products, "product"),
        (&mut parsed.valid_products, valid_products, "valid-product"),
    ] {
        check_unique(edits.iter().map(|edit| edit.product_index), label)?;
        for edit in edits {
            cancelled(cancel)?;
            patch_indexed(records, edit.product_index.into(), edit.item_id, label)?;
        }
    }
    validate_references(&parsed)?;
    cancelled(cancel)?;
    parsed.write()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Vec<u8> {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"TZSH");
        bytes.extend_from_slice(&7_u16.to_le_bytes());
        bytes.extend_from_slice(&1_u16.to_le_bytes());
        bytes.extend_from_slice(&1_u16.to_le_bytes());
        bytes.extend_from_slice(&1_u16.to_le_bytes());
        bytes.extend_from_slice(&52_u32.to_le_bytes());
        let mut shop = [0_u8; SHOP_BYTES];
        write_u16(&mut shop, 16, 1);
        shop[18] = 3;
        write_u16(&mut shop, 20, 0);
        shop[22..24].copy_from_slice(&[0xaa, 0xbb]);
        bytes.extend_from_slice(&shop);
        let mut inventory = [0_u8; INVENTORY_BYTES];
        write_u16(&mut inventory, 0, u16::MAX);
        write_u16(&mut inventory, 2, 1);
        write_u16(&mut inventory, 4, 0);
        inventory[6..8].copy_from_slice(&[0xcc, 0xdd]);
        bytes.extend_from_slice(&inventory);
        bytes.extend_from_slice(&10_u16.to_le_bytes());
        bytes.extend_from_slice(&[0xee, 0xff]);
        bytes.extend_from_slice(&10_u16.to_le_bytes());
        bytes
    }

    #[test]
    fn patches_and_appends_shop_records_while_preserving_reserved_bytes() {
        let patch = br#"
ShopEntryHelpers:
- CommandArgument: 104
  UnlockMenuFlag: 42
  NameID: 1200
  ShopKeeperEntityID: 1865
  PosX: 134
  PosY: 150
  PosZ: -591
  ExtraInventoryBitMask: 130
  SoundID: 1
  InventoryCount: 1
  ShopID: 3
  Unk19: 2
  InventoryStartIndex: 1
InventoryEntryHelpers:
- InventoryIndex: 1
  UnlockEventID: 65535
  ProductCount: 1
  ProductStartIndex: 1
ProductEntryHelpers:
- ProductIndex: 1
  ItemID: 67
ValidProductEntryHelpers:
- ProductIndex: 1
  ItemID: 67
"#;
        let output = patch_shop_table(&fixture(), patch, &|| false).unwrap();
        assert_eq!(&output[..4], b"TZSH");
        assert_eq!(u16::from_le_bytes(output[6..8].try_into().unwrap()), 1);
        assert_eq!(u16::from_le_bytes(output[8..10].try_into().unwrap()), 2);
        assert_eq!(u16::from_le_bytes(output[10..12].try_into().unwrap()), 2);
        assert_eq!(&output[HEADER_BYTES + 22..HEADER_BYTES + 24], &[0xaa, 0xbb]);
        assert_eq!(output[HEADER_BYTES + 18], 3);
        assert_eq!(
            &output[HEADER_BYTES + SHOP_BYTES + 6..HEADER_BYTES + SHOP_BYTES + 8],
            &[0xcc, 0xdd]
        );
        assert_eq!(output.len(), 66);
        assert_eq!(&output[60..62], &[0xee, 0xff]);
        assert_eq!(u16::from_le_bytes(output[64..66].try_into().unwrap()), 67);
    }

    #[test]
    fn rejects_products_missing_from_valid_table() {
        let patch = br#"
ProductEntryHelpers:
- ProductIndex: 0
  ItemID: 67
"#;
        assert!(matches!(
            patch_shop_table(&fixture(), patch, &|| false),
            Err(ListPatchError::InvalidShopPatch(message))
                if message.contains("missing from the valid-product table")
        ));
    }

    #[test]
    fn rejects_non_sequential_indexes() {
        let patch = br#"
ProductEntryHelpers:
- ProductIndex: 2
  ItemID: 67
"#;
        assert!(matches!(
            patch_shop_table(&fixture(), patch, &|| false),
            Err(ListPatchError::InvalidShopPatch(message))
                if message.contains("not sequential")
        ));
    }

    #[test]
    fn cancellation_returns_no_output() {
        assert_eq!(
            patch_shop_table(&fixture(), b"ProductEntryHelpers: []", &|| true),
            Err(ListPatchError::Cancelled)
        );
    }
}
