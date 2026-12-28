//! Talk messages.

use std::cell::Cell;

use crate::{ListPatchError, MAX_PATCH_BYTES, MAX_TABLE_BYTES, patch_libretto_table};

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
fn updates_existing_and_appends_new_messages() {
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
fn rejects_malformed_tables_and_edits() {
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
fn is_bounded_and_cancellable_without_mutating_input() {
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
