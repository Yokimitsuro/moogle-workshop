//! Items and their statistics.

use std::cell::Cell;

use crate::{ListPatchError, MAX_PATCH_BYTES, MAX_TABLE_BYTES, patch_item_table};

fn item_table() -> Vec<u8> {
    let mut table = Vec::new();
    table.extend_from_slice(&6_u32.to_le_bytes());
    table.extend_from_slice(&2_u32.to_le_bytes());
    let mut first = [0_u8; 24];
    first[..2].copy_from_slice(&1_u16.to_le_bytes());
    first[2] = 2;
    first[3] = 0xA5;
    first[8..10].copy_from_slice(&10_u16.to_le_bytes());
    table.extend_from_slice(&first);
    let mut third = [0_u8; 24];
    third[..2].copy_from_slice(&3_u16.to_le_bytes());
    third[2] = 21;
    third[23] = 0x5A;
    table.extend_from_slice(&third);
    table.extend_from_slice(&0_u32.to_le_bytes());
    table.extend_from_slice(&1_u32.to_le_bytes());
    let mut stat = [0_u8; 16];
    stat[..2].copy_from_slice(&7_u16.to_le_bytes());
    stat[4] = 2;
    stat[15] = 0xCC;
    table.extend_from_slice(&stat);
    table
}

fn item_ids(table: &[u8]) -> Vec<u16> {
    let count = u32::from_le_bytes(table[4..8].try_into().unwrap()) as usize;
    (0..count)
        .map(|index| {
            let offset = 8 + index * 24;
            u16::from_le_bytes(table[offset..offset + 2].try_into().unwrap())
        })
        .collect()
}

#[test]
fn updates_existing_and_inserts_new_records() {
    let original = item_table();
    let output = patch_item_table(
        &original,
        br#"
Items:
- Id: 1
  Name: 100
- Id: 2
  Type: Keyblade
  Flag1: 25
  StatEntry: 80
  InsertAfter: 1
- Id: 4
  Type: Form
  InsertAfter: 2
Stats:
- Id: 7
  Attack: 9
- Id: 8
  Ability: 412
  Magic: 7
  FireResistance: 100
"#,
        &|| false,
    )
    .unwrap();
    assert_eq!(item_ids(&output), vec![1, 2, 4, 3]);
    assert_eq!(output[11], 0xA5);
    assert_eq!(u16::from_le_bytes(output[16..18].try_into().unwrap()), 100);
    assert_eq!(output[8 + 24 + 2], 2);
    assert_eq!(output[8 + 24 + 4], 25);
    assert_eq!(
        u16::from_le_bytes(output[8 + 24 + 6..8 + 24 + 8].try_into().unwrap()),
        80
    );
    assert_eq!(output[8 + 48 + 2], 21);
    assert_eq!(output[8 + 72 + 23], 0x5A);
    let stats = 8 + 4 * 24;
    assert_eq!(
        u32::from_le_bytes(output[stats + 4..stats + 8].try_into().unwrap()),
        2
    );
    assert_eq!(output[stats + 8 + 4], 9);
    assert_eq!(output[stats + 8 + 15], 0xCC);
    assert_eq!(
        u16::from_le_bytes(output[stats + 24..stats + 26].try_into().unwrap()),
        8
    );
    assert_eq!(
        u16::from_le_bytes(output[stats + 26..stats + 28].try_into().unwrap()),
        412
    );
    assert_eq!(output[stats + 29], 7);
    assert_eq!(output[stats + 33], 100);
    assert_eq!(original, item_table());
}

#[test]
fn rejects_malformed_tables_and_edits() {
    let original = item_table();
    for length in 0..original.len() {
        assert!(
            patch_item_table(&original[..length], b"Items: [{ Id: 1, Name: 2 }]", &|| {
                false
            })
            .is_err()
        );
    }
    let mut wrong_item_version = original.clone();
    wrong_item_version[0] = 5;
    assert!(
        patch_item_table(&wrong_item_version, b"Items: [{ Id: 1, Name: 2 }]", &|| {
            false
        })
        .is_err()
    );
    let mut wrong_stat_version = original.clone();
    wrong_stat_version[56] = 1;
    assert!(
        patch_item_table(&wrong_stat_version, b"Items: [{ Id: 1, Name: 2 }]", &|| {
            false
        })
        .is_err()
    );
    let mut duplicate_item = original.clone();
    duplicate_item[32..34].copy_from_slice(&1_u16.to_le_bytes());
    assert!(patch_item_table(&duplicate_item, b"Items: [{ Id: 1, Name: 2 }]", &|| false).is_err());
    let mut duplicate_stat = original.clone();
    duplicate_stat.extend_from_slice(&original[64..80]);
    duplicate_stat[60..64].copy_from_slice(&2_u32.to_le_bytes());
    assert!(patch_item_table(&duplicate_stat, b"Items: [{ Id: 1, Name: 2 }]", &|| false).is_err());
    let mut unknown_category = original.clone();
    unknown_category[10] = 24;
    assert!(
        patch_item_table(&unknown_category, b"Items: [{ Id: 1, Name: 2 }]", &|| false).is_err()
    );
    let mut trailing = original.clone();
    trailing.push(0);
    assert!(patch_item_table(&trailing, b"Items: [{ Id: 1, Name: 2 }]", &|| false).is_err());
    for yaml in [
        "{}",
        "Unknown: []",
        "Items: [{ Id: 1 }]",
        "Stats: [{ Id: 7 }]",
        "Items: [{ Id: 1, Name: 2 }, { Id: 1, Name: 3 }]",
        "Stats: [{ Id: 7, Attack: 2 }, { Id: 7, Magic: 3 }]",
        "Items: [{ Id: 2, Type: Keyblade, InsertBefore: 1, InsertAfter: 3 }]",
        "Items: [{ Id: 2, Type: Keyblade, InsertAfter: 99 }]",
        "Items: [{ Id: 1, Name: 2, InsertAfter: 3 }]",
        "Items: [{ Id: 2, Name: 2 }]",
        "Items: [{ Id: 2, Type: Unknown }]",
        "Items: [{ Id: 2, Type: 24 }]",
        "Items: [{ Id: 1, Rank: D }]",
    ] {
        assert!(
            patch_item_table(&original, yaml.as_bytes(), &|| false).is_err(),
            "accepted {yaml}"
        );
    }
}

#[test]
fn is_bounded_and_cancellable_without_mutating_input() {
    let original = item_table();
    let yaml = b"Items: [{ Id: 1, Name: 2 }]";
    assert!(matches!(
        patch_item_table(&vec![0; MAX_TABLE_BYTES + 1], yaml, &|| false),
        Err(ListPatchError::TableTooLarge)
    ));
    assert!(matches!(
        patch_item_table(&original, &vec![b' '; MAX_PATCH_BYTES + 1], &|| false),
        Err(ListPatchError::PatchTooLarge)
    ));
    let complete_calls = Cell::new(0);
    patch_item_table(&original, yaml, &|| {
        complete_calls.set(complete_calls.get() + 1);
        false
    })
    .unwrap();
    for stop in 1..=complete_calls.get() {
        let calls = Cell::new(0);
        assert!(matches!(
            patch_item_table(&original, yaml, &|| {
                calls.set(calls.get() + 1);
                calls.get() == stop
            }),
            Err(ListPatchError::Cancelled)
        ));
        assert_eq!(original, item_table());
    }
}
