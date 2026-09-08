use super::*;
use std::cell::Cell;

// Hand-authored fixture: type 3, two entries of exactly 12 bytes.
fn golden() -> Vec<u8> {
    vec![
        3, 0, 2, 0, 2, 0, 91, 1, 0, 4, 9, 3, 52, 18, 7, 0, 7, 0, 8, 0, 1, 8, 2, 1, 33, 0, 9, 0,
    ]
}

#[test]
fn patches_only_declared_fields_and_preserves_layout() {
    let original = golden();
    let output = patch_treasure_table(
        &original,
        b"2:\n  ItemId: 347\n  EventId: 4660\n7:\n  Type: 2\n  WorldId: 9\n  RoomIndex: 5\n  RoomChestIndex: 4\n  OverallChestIndex: 11\n",
        &|| false,
    )
    .unwrap();
    assert_eq!(original.len(), output.len());
    assert_eq!(&output[..6], &original[..6]);
    assert_eq!(&output[6..8], &347_u16.to_le_bytes());
    assert_eq!(&output[8..12], &original[8..12]);
    assert_eq!(&output[12..14], &4660_u16.to_le_bytes());
    assert_eq!(&output[16..20], &original[16..20]);
    assert_eq!(&output[20..24], &[2, 9, 5, 4]);
    assert_eq!(&output[24..26], &original[24..26]);
    assert_eq!(&output[26..28], &11_u16.to_le_bytes());
    assert_eq!(original, golden());
}

#[test]
fn rejects_every_truncation_wrong_headers_trailing_data_and_duplicate_ids() {
    let original = golden();
    for length in 0..original.len() {
        assert!(patch_treasure_table(&original[..length], b"2: { ItemId: 1 }", &|| false).is_err());
    }
    let mut wrong_type = original.clone();
    wrong_type[0] = 2;
    assert!(patch_treasure_table(&wrong_type, b"2: { ItemId: 1 }", &|| false).is_err());
    let mut trailing = original.clone();
    trailing.push(0);
    assert!(patch_treasure_table(&trailing, b"2: { ItemId: 1 }", &|| false).is_err());
    let mut duplicate = original;
    duplicate[16..18].copy_from_slice(&2_u16.to_le_bytes());
    assert!(patch_treasure_table(&duplicate, b"2: { ItemId: 1 }", &|| false).is_err());
}

#[test]
fn rejects_missing_duplicate_empty_unknown_and_out_of_range_edits() {
    let original = golden();
    for yaml in [
        "99: { ItemId: 1 }",
        "2: { ItemId: 1 }\n2: { ItemId: 2 }",
        "2: {}",
        "2: { UnknownField: 1 }",
        "2: { Type: 256 }",
        "{}",
    ] {
        assert!(
            patch_treasure_table(&original, yaml.as_bytes(), &|| false).is_err(),
            "accepted {yaml}"
        );
    }
}

#[test]
fn enforces_size_limits_and_cancellation_without_mutating_input() {
    let original = golden();
    assert!(matches!(
        patch_treasure_table(&vec![0; MAX_TABLE_BYTES + 1], b"2: { ItemId: 1 }", &|| {
            false
        }),
        Err(ListPatchError::TableTooLarge)
    ));
    assert!(matches!(
        patch_treasure_table(&original, &vec![b' '; MAX_PATCH_BYTES + 1], &|| false),
        Err(ListPatchError::PatchTooLarge)
    ));

    let complete_calls = Cell::new(0);
    patch_treasure_table(&original, b"2: { ItemId: 1 }", &|| {
        complete_calls.set(complete_calls.get() + 1);
        false
    })
    .unwrap();
    for stop in 1..=complete_calls.get() {
        let calls = Cell::new(0);
        let result = patch_treasure_table(&original, b"2: { ItemId: 1 }", &|| {
            calls.set(calls.get() + 1);
            calls.get() == stop
        });
        assert!(matches!(result, Err(ListPatchError::Cancelled)));
        assert_eq!(original, golden());
    }
}

fn object_table() -> Vec<u8> {
    let mut table = vec![0; 8 + 2 * 96 + 8];
    table[..4].copy_from_slice(&3_u32.to_le_bytes());
    table[4..8].copy_from_slice(&2_u32.to_le_bytes());
    table[8..12].copy_from_slice(&1_u32.to_le_bytes());
    table[12] = 4;
    table[16..21].copy_from_slice(b"MODEL");
    table[80..82].copy_from_slice(&0x0020_u16.to_le_bytes());
    table[82] = 2;
    table[84..86].copy_from_slice(&11_u16.to_le_bytes());
    table[86..88].copy_from_slice(&12_u16.to_le_bytes());
    table[88..92].copy_from_slice(&50_f32.to_le_bytes());
    table[92..96].copy_from_slice(&[13, 14, 1, 11]);
    table[104..108].copy_from_slice(&9_u32.to_le_bytes());
    table
}

#[test]
fn object_patch_updates_partial_fields_and_appends_new_ids() {
    let original = object_table();
    let output = patch_object_entry_table(
        &original,
        br#"
1:
  ModelName: CHANGED
  ObjectTargetType: M
  NoApdx: true
  Scissoring: false
0x0A03:
  ObjectId: 0x0A03
  ObjectType: WEAPON
  WeaponJoint: 25
  ModelName: W_EX010_RF
  AnimationName: ''
  Weight: 100
  Page: 17
  ObjectShadowSize: SmallShadow
  ObjectForm: Default
"#,
        &|| false,
    )
    .unwrap();
    assert_eq!(u32::from_le_bytes(output[4..8].try_into().unwrap()), 3);
    assert_eq!(&output[16..23], b"CHANGED");
    assert_eq!(output[23], 0);
    assert_eq!(
        u16::from_le_bytes(output[80..82].try_into().unwrap()),
        0x0021
    );
    assert_eq!(output[82], 0);
    assert_eq!(&output[104..200], &original[104..200]);
    let added = 200;
    assert_eq!(
        u32::from_le_bytes(output[added..added + 4].try_into().unwrap()),
        0x0A03
    );
    assert_eq!(output[added + 4], 5);
    assert_eq!(output[added + 7], 25);
    assert_eq!(&output[added + 8..added + 18], b"W_EX010_RF");
    assert_eq!(
        f32::from_le_bytes(output[added + 80..added + 84].try_into().unwrap()),
        100.0
    );
    assert_eq!(&original, &object_table());
}

#[test]
fn object_patch_rejects_invalid_tables_and_edits() {
    let original = object_table();
    for length in 0..original.len() {
        assert!(
            patch_object_entry_table(&original[..length], b"1: { ModelName: VALID }", &|| false)
                .is_err()
        );
    }
    let mut duplicate = original.clone();
    duplicate[104..108].copy_from_slice(&1_u32.to_le_bytes());
    assert!(patch_object_entry_table(&duplicate, b"1: { ModelName: VALID }", &|| false).is_err());
    let mut trailing = original.clone();
    *trailing.last_mut().unwrap() = 1;
    assert!(patch_object_entry_table(&trailing, b"1: { ModelName: VALID }", &|| false).is_err());
    for yaml in [
        "{}",
        "1: {}",
        "1: { ObjectId: 2, ModelName: VALID }",
        "1: { Unknown: 1 }",
        "1: { ModelName: '01234567890123456789012345678901' }",
        "1: { Weight: .nan }",
        "1: { ObjectType: UNKNOWN }",
        "1: { ModelName: A }\n0x1: { ModelName: B }",
    ] {
        assert!(
            patch_object_entry_table(&original, yaml.as_bytes(), &|| false).is_err(),
            "accepted {yaml}"
        );
    }
}

#[test]
fn object_patch_is_bounded_and_cancellable_without_mutating_input() {
    let original = object_table();
    assert!(matches!(
        patch_object_entry_table(
            &vec![0; MAX_TABLE_BYTES + 1],
            b"1: { ModelName: VALID }",
            &|| false
        ),
        Err(ListPatchError::TableTooLarge)
    ));
    assert!(matches!(
        patch_object_entry_table(&original, &vec![b' '; MAX_PATCH_BYTES + 1], &|| false),
        Err(ListPatchError::PatchTooLarge)
    ));
    let complete_calls = Cell::new(0);
    patch_object_entry_table(&original, b"1: { ModelName: VALID }", &|| {
        complete_calls.set(complete_calls.get() + 1);
        false
    })
    .unwrap();
    for stop in 1..=complete_calls.get() {
        let calls = Cell::new(0);
        assert!(matches!(
            patch_object_entry_table(&original, b"1: { ModelName: VALID }", &|| {
                calls.set(calls.get() + 1);
                calls.get() == stop
            }),
            Err(ListPatchError::Cancelled)
        ));
        assert_eq!(original, object_table());
    }
}

fn local_set_table() -> Vec<u8> {
    vec![1, 0, 0, 0, 2, 0, 0, 0, 0x33, 0, 9, 0, 0x40, 0, 0x10, 0]
}

#[test]
fn local_set_patch_updates_existing_and_appends_new_ids_in_numeric_order() {
    let original = local_set_table();
    let output = patch_local_set_table(
        &original,
        b"- ProgramId: 0x1303\n  MapNumber: 3\n- ProgramId: 0x40\n  MapNumber: 7\n- ProgramId: 0x1301\n  MapNumber: 1\n",
        &|| false,
    )
    .unwrap();
    assert_eq!(u32::from_le_bytes(output[4..8].try_into().unwrap()), 4);
    assert_eq!(&output[8..12], &original[8..12]);
    assert_eq!(&output[12..16], &[0x40, 0, 7, 0]);
    assert_eq!(&output[16..20], &[0x01, 0x13, 1, 0]);
    assert_eq!(&output[20..24], &[0x03, 0x13, 3, 0]);
    assert_eq!(original, local_set_table());
}

#[test]
fn local_set_patch_rejects_malformed_tables_and_edits() {
    let original = local_set_table();
    for length in 0..original.len() {
        assert!(
            patch_local_set_table(
                &original[..length],
                b"- { ProgramId: 1, MapNumber: 2 }",
                &|| false
            )
            .is_err()
        );
    }
    let mut wrong_version = original.clone();
    wrong_version[0] = 2;
    assert!(
        patch_local_set_table(&wrong_version, b"- { ProgramId: 1, MapNumber: 2 }", &|| {
            false
        })
        .is_err()
    );
    let mut duplicate = original.clone();
    duplicate[12..14].copy_from_slice(&0x33_u16.to_le_bytes());
    assert!(
        patch_local_set_table(&duplicate, b"- { ProgramId: 1, MapNumber: 2 }", &|| false).is_err()
    );
    for yaml in [
        "[]",
        "- { ProgramId: 1 }",
        "- { MapNumber: 2 }",
        "- { ProgramId: 1, MapNumber: 2, Unknown: 3 }",
        "- { ProgramId: 1, MapNumber: 2 }\n- { ProgramId: 0x1, MapNumber: 3 }",
        "- { ProgramId: 65536, MapNumber: 2 }",
    ] {
        assert!(
            patch_local_set_table(&original, yaml.as_bytes(), &|| false).is_err(),
            "accepted {yaml}"
        );
    }
}

#[test]
fn local_set_patch_is_bounded_and_cancellable_without_mutating_input() {
    let original = local_set_table();
    let yaml = b"- { ProgramId: 1, MapNumber: 2 }";
    assert!(matches!(
        patch_local_set_table(&vec![0; MAX_TABLE_BYTES + 1], yaml, &|| false),
        Err(ListPatchError::TableTooLarge)
    ));
    assert!(matches!(
        patch_local_set_table(&original, &vec![b' '; MAX_PATCH_BYTES + 1], &|| false),
        Err(ListPatchError::PatchTooLarge)
    ));
    let complete_calls = Cell::new(0);
    patch_local_set_table(&original, yaml, &|| {
        complete_calls.set(complete_calls.get() + 1);
        false
    })
    .unwrap();
    for stop in 1..=complete_calls.get() {
        let calls = Cell::new(0);
        assert!(matches!(
            patch_local_set_table(&original, yaml, &|| {
                calls.set(calls.get() + 1);
                calls.get() == stop
            }),
            Err(ListPatchError::Cancelled)
        ));
        assert_eq!(original, local_set_table());
    }
}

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
fn item_patch_updates_existing_and_inserts_new_records() {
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
fn item_patch_rejects_malformed_tables_and_edits() {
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
        "Items: [{ Id: 1, Rank: C }]",
    ] {
        assert!(
            patch_item_table(&original, yaml.as_bytes(), &|| false).is_err(),
            "accepted {yaml}"
        );
    }
}

#[test]
fn item_patch_is_bounded_and_cancellable_without_mutating_input() {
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

fn libretto_table() -> Vec<u8> {
    let mut table = Vec::new();
    table.extend_from_slice(&3_u32.to_le_bytes());
    table.extend_from_slice(&2_u32.to_le_bytes());
    table.extend_from_slice(&10_u16.to_le_bytes());
    table.extend_from_slice(&2_u16.to_le_bytes());
    table.extend_from_slice(&24_u32.to_le_bytes());
    table.extend_from_slice(&20_u16.to_le_bytes());
    table.extend_from_slice(&3_u16.to_le_bytes());
    table.extend_from_slice(&28_u32.to_le_bytes());
    table.extend_from_slice(&0_u32.to_le_bytes());
    table.extend_from_slice(&1_u16.to_le_bytes());
    table.extend_from_slice(&1_u16.to_le_bytes());
    table.extend_from_slice(&0x1234_u16.to_le_bytes());
    table.extend_from_slice(&0xBBAA_u16.to_le_bytes());
    table.extend_from_slice(&0_u32.to_le_bytes());
    table
}

#[test]
fn libretto_patch_updates_existing_and_appends_new_messages() {
    let original = libretto_table();
    let output = patch_libretto_table(
        &original,
        br#"
- TalkMessageId: 20
  Type: 1
  Contents:
  - { CodeType: 1, Unknown: 2, TextId: 4660 }
  - { CodeType: 0x100, Unknown: 3, TextId: 22136 }
- TalkMessageId: 30
  Type: 2
  Contents:
  - { CodeType: 1, Unknown: 1, TextId: 99 }
"#,
        &|| false,
    )
    .unwrap();

    assert_eq!(u32::from_le_bytes(output[4..8].try_into().unwrap()), 3);
    assert_eq!(&output[8..12], &[10, 0, 2, 0]);
    assert_eq!(&output[16..20], &[20, 0, 1, 0]);
    assert_eq!(&output[24..28], &[30, 0, 2, 0]);
    assert_eq!(u32::from_le_bytes(output[12..16].try_into().unwrap()), 32);
    assert_eq!(u32::from_le_bytes(output[20..24].try_into().unwrap()), 36);
    assert_eq!(u32::from_le_bytes(output[28..32].try_into().unwrap()), 56);
    assert_eq!(&output[32..36], &[0; 4]);
    assert_eq!(&output[36..44], &[1, 0, 2, 0, 0x34, 0x12, 0, 0]);
    assert_eq!(&output[44..52], &[0, 1, 3, 0, 0x78, 0x56, 0, 0]);
    assert_eq!(&output[52..56], &[0; 4]);
    assert_eq!(&output[56..64], &[1, 0, 1, 0, 99, 0, 0, 0]);
    assert_eq!(&output[64..68], &[0; 4]);
    assert_eq!(original, libretto_table());
}

#[test]
fn libretto_patch_rejects_malformed_tables_and_edits() {
    let original = libretto_table();
    let yaml = b"- { TalkMessageId: 20, Type: 1, Contents: [] }";
    for length in 0..original.len() {
        assert!(patch_libretto_table(&original[..length], yaml, &|| false).is_err());
    }
    let mut wrong_version = original.clone();
    wrong_version[0] = 2;
    assert!(patch_libretto_table(&wrong_version, yaml, &|| false).is_err());
    let mut duplicate = original.clone();
    duplicate[16..18].copy_from_slice(&10_u16.to_le_bytes());
    assert!(patch_libretto_table(&duplicate, yaml, &|| false).is_err());
    let mut unknown_type = original.clone();
    unknown_type[10..12].copy_from_slice(&4_u16.to_le_bytes());
    assert!(patch_libretto_table(&unknown_type, yaml, &|| false).is_err());
    let mut first_offset = original.clone();
    first_offset[12..16].copy_from_slice(&25_u32.to_le_bytes());
    assert!(patch_libretto_table(&first_offset, yaml, &|| false).is_err());
    let mut decreasing = original.clone();
    decreasing[20..24].copy_from_slice(&23_u32.to_le_bytes());
    assert!(patch_libretto_table(&decreasing, yaml, &|| false).is_err());
    let mut wrong_block_length = original.clone();
    wrong_block_length[20..24].copy_from_slice(&29_u32.to_le_bytes());
    assert!(patch_libretto_table(&wrong_block_length, yaml, &|| false).is_err());
    let mut missing_header = original.clone();
    missing_header[24] = 1;
    assert!(patch_libretto_table(&missing_header, yaml, &|| false).is_err());
    let mut zero_code = original.clone();
    zero_code[28..30].fill(0);
    assert!(patch_libretto_table(&zero_code, yaml, &|| false).is_err());
    let mut trailing = original.clone();
    trailing.push(0);
    assert!(patch_libretto_table(&trailing, yaml, &|| false).is_err());

    for invalid in [
        "[]",
        "- { TalkMessageId: 20, Type: 1 }",
        "- { TalkMessageId: 20, Type: 1, Contents: [], Unknown: 2 }",
        "- { TalkMessageId: 20, Type: 4, Contents: [] }",
        "- { TalkMessageId: 20, Type: 1, Contents: [] }\n- { TalkMessageId: 20, Type: 2, Contents: [] }",
        "- { TalkMessageId: 20, Type: 1, Contents: [{ CodeType: 0, Unknown: 1, TextId: 2 }] }",
        "- { TalkMessageId: 20, Type: 1, Contents: [{ CodeType: 2, Unknown: 1, TextId: 2 }] }",
        "- { TalkMessageId: 20, Type: 1, Contents: [{ CodeType: 0x114, Unknown: 1, TextId: 2 }] }",
    ] {
        assert!(
            patch_libretto_table(&original, invalid.as_bytes(), &|| false).is_err(),
            "accepted {invalid}"
        );
    }
}

#[test]
fn libretto_patch_is_bounded_and_cancellable_without_mutating_input() {
    let original = libretto_table();
    let yaml = b"- { TalkMessageId: 20, Type: 1, Contents: [] }";
    assert!(matches!(
        patch_libretto_table(&vec![0; MAX_TABLE_BYTES + 1], yaml, &|| false),
        Err(ListPatchError::TableTooLarge)
    ));
    assert!(matches!(
        patch_libretto_table(&original, &vec![b' '; MAX_PATCH_BYTES + 1], &|| false),
        Err(ListPatchError::PatchTooLarge)
    ));
    let complete_calls = Cell::new(0);
    patch_libretto_table(&original, yaml, &|| {
        complete_calls.set(complete_calls.get() + 1);
        false
    })
    .unwrap();
    for stop in 1..=complete_calls.get() {
        let calls = Cell::new(0);
        assert!(matches!(
            patch_libretto_table(&original, yaml, &|| {
                calls.set(calls.get() + 1);
                calls.get() == stop
            }),
            Err(ListPatchError::Cancelled)
        ));
        assert_eq!(original, libretto_table());
    }
}
