use super::{
    ListPatchError, MAX_PATCH_BYTES, MAX_PATCH_ENTRIES, MAX_TABLE_BYTES, cancelled, write_u16,
};
use serde::Deserialize;
use std::collections::BTreeSet;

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
    if u16::from_le_bytes(original[4..6].try_into().expect("fixed header")) != 7 {
        return Err(ListPatchError::InvalidShopTable("unexpected file type"));
    }
    let shop_count = u16::from_le_bytes(original[6..8].try_into().expect("fixed header")) as usize;
    let inventory_count =
        u16::from_le_bytes(original[8..10].try_into().expect("fixed header")) as usize;
    let product_count =
        u16::from_le_bytes(original[10..12].try_into().expect("fixed header")) as usize;
    let valid_offset =
        u32::from_le_bytes(original[12..16].try_into().expect("fixed header")) as usize;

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
        let count = u16::from_le_bytes(record[16..18].try_into().expect("fixed count")) as usize;
        let start = u16::from_le_bytes(record[20..22].try_into().expect("fixed offset")) as usize;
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
        let count = u16::from_le_bytes(record[2..4].try_into().expect("fixed count")) as usize;
        let start = u16::from_le_bytes(record[4..6].try_into().expect("fixed offset")) as usize;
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

/// Applies bounded helper records to a validated KH2 shop table.
///
/// Shops are selected by `ShopID`; indexed inventory and product edits may
/// replace an existing record or append exactly one sequential record. Every
/// referenced product must also be present in the valid-product table.
pub fn patch_shop_table(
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
    let mut parsed = parse_original(original, cancel)?;
    let document: Document = serde_yaml_ng::from_slice(patch_yaml)
        .map_err(|error| ListPatchError::InvalidShopPatch(error.to_string()))?;
    let edit_count = document
        .shop_entry_helpers
        .len()
        .saturating_add(document.inventory_entry_helpers.len())
        .saturating_add(document.product_entry_helpers.len())
        .saturating_add(document.valid_product_entry_helpers.len());
    if edit_count == 0 {
        return Err(ListPatchError::InvalidShopPatch(
            "at least one shop edit is required".into(),
        ));
    }
    if edit_count > MAX_PATCH_ENTRIES {
        return Err(ListPatchError::InvalidShopPatch(
            "too many shop edits".into(),
        ));
    }

    let mut edited_shop_ids = BTreeSet::new();
    for edit in document.shop_entry_helpers {
        cancelled(cancel)?;
        if !edited_shop_ids.insert(edit.shop_id) {
            return Err(ListPatchError::InvalidShopPatch(format!(
                "duplicate shop id {}",
                edit.shop_id
            )));
        }
        let mut record = [0_u8; SHOP_BYTES];
        record[0..2].copy_from_slice(&edit.command_argument.to_le_bytes());
        record[2..4].copy_from_slice(&edit.unlock_menu_flag.to_le_bytes());
        record[4..6].copy_from_slice(&edit.name_id.to_le_bytes());
        record[6..8].copy_from_slice(&edit.shop_keeper_entity_id.to_le_bytes());
        record[8..10].copy_from_slice(&edit.pos_x.to_le_bytes());
        record[10..12].copy_from_slice(&edit.pos_y.to_le_bytes());
        record[12..14].copy_from_slice(&edit.pos_z.to_le_bytes());
        record[14] = edit.extra_inventory_bit_mask;
        record[15] = edit.sound_id;
        write_u16(&mut record, 16, edit.inventory_count);
        record[18] = edit.shop_id;
        record[19] = edit.unk19;
        write_u16(&mut record, 20, edit.inventory_start_index);
        if let Some(existing) = parsed
            .shops
            .iter_mut()
            .find(|entry| entry[18] == edit.shop_id)
        {
            record[22..24].copy_from_slice(&existing[22..24]);
            *existing = record;
        } else {
            parsed.shops.push(record);
        }
    }

    let mut inventory_indexes = BTreeSet::new();
    for edit in document.inventory_entry_helpers {
        cancelled(cancel)?;
        if !inventory_indexes.insert(edit.inventory_index) {
            return Err(ListPatchError::InvalidShopPatch(format!(
                "duplicate inventory index {}",
                edit.inventory_index
            )));
        }
        let index = edit.inventory_index as usize;
        let mut record = [0_u8; INVENTORY_BYTES];
        write_u16(&mut record, 0, edit.unlock_event_id);
        write_u16(&mut record, 2, edit.product_count);
        write_u16(&mut record, 4, edit.product_start_index);
        if let Some(existing) = parsed.inventories.get(index) {
            record[6..8].copy_from_slice(&existing[6..8]);
        }
        patch_indexed(&mut parsed.inventories, index, record, "inventory")?;
    }

    let mut product_indexes = BTreeSet::new();
    for edit in document.product_entry_helpers {
        cancelled(cancel)?;
        if !product_indexes.insert(edit.product_index) {
            return Err(ListPatchError::InvalidShopPatch(format!(
                "duplicate product index {}",
                edit.product_index
            )));
        }
        patch_indexed(
            &mut parsed.products,
            edit.product_index as usize,
            edit.item_id,
            "product",
        )?;
    }

    let mut valid_indexes = BTreeSet::new();
    for edit in document.valid_product_entry_helpers {
        cancelled(cancel)?;
        if !valid_indexes.insert(edit.product_index) {
            return Err(ListPatchError::InvalidShopPatch(format!(
                "duplicate valid-product index {}",
                edit.product_index
            )));
        }
        patch_indexed(
            &mut parsed.valid_products,
            edit.product_index as usize,
            edit.item_id,
            "valid-product",
        )?;
    }
    validate_references(&parsed)?;

    if parsed.shops.len() > u16::MAX as usize
        || parsed.inventories.len() > u16::MAX as usize
        || parsed.products.len() > u16::MAX as usize
    {
        return Err(ListPatchError::TableTooLarge);
    }
    let shops_end = checked_region_end(HEADER_BYTES, parsed.shops.len(), SHOP_BYTES)?;
    let inventories_end = checked_region_end(shops_end, parsed.inventories.len(), INVENTORY_BYTES)?;
    let products_end = checked_region_end(inventories_end, parsed.products.len(), PRODUCT_BYTES)?;
    let valid_offset = products_end
        .checked_add(parsed.padding.len())
        .ok_or(ListPatchError::TableTooLarge)?;
    let output_len = checked_region_end(valid_offset, parsed.valid_products.len(), PRODUCT_BYTES)?;
    if output_len > MAX_TABLE_BYTES || valid_offset > u32::MAX as usize {
        return Err(ListPatchError::TableTooLarge);
    }

    let mut output = Vec::with_capacity(output_len);
    output.extend_from_slice(b"TZSH");
    output.extend_from_slice(&7_u16.to_le_bytes());
    output.extend_from_slice(&(parsed.shops.len() as u16).to_le_bytes());
    output.extend_from_slice(&(parsed.inventories.len() as u16).to_le_bytes());
    output.extend_from_slice(&(parsed.products.len() as u16).to_le_bytes());
    output.extend_from_slice(&(valid_offset as u32).to_le_bytes());
    for record in parsed.shops {
        output.extend_from_slice(&record);
    }
    for record in parsed.inventories {
        output.extend_from_slice(&record);
    }
    for item_id in parsed.products {
        output.extend_from_slice(&item_id.to_le_bytes());
    }
    output.extend_from_slice(&parsed.padding);
    for item_id in parsed.valid_products {
        output.extend_from_slice(&item_id.to_le_bytes());
    }
    cancelled(cancel)?;
    Ok(output)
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
