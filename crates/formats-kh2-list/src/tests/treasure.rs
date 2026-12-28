//! Treasures.

use std::cell::Cell;

use crate::{ListPatchError, MAX_PATCH_BYTES, MAX_TABLE_BYTES, patch_treasure_table};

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
fn accepts_documented_legacy_names_and_signed_indexes() {
    let original = golden();
    let output = patch_treasure_table(
        &original,
        b"2: { Id: 2, ItemId: 347, Type: Event, World: 4, Room: 5, EventId: -1, OverallChestIndex: -2 }",
        &|| false,
    )
    .unwrap();

    assert_eq!(u16::from_le_bytes(output[6..8].try_into().unwrap()), 347);
    assert_eq!(&output[..6], &original[..6]);
    assert_eq!(&output[8..11], &[1, 4, 5]);
    assert_eq!(&output[11..12], &original[11..12]);
    assert_eq!(&output[12..14], &(-1_i16).to_le_bytes());
    assert_eq!(&output[14..16], &(-2_i16).to_le_bytes());
    assert_eq!(&output[16..], &original[16..]);
}

#[test]
fn appends_only_an_explicit_matching_new_identity() {
    let original = golden();
    let output = patch_treasure_table(
        &original,
        b"593: { Id: 593, ItemId: 7, Type: Event, World: 4, Room: 9 }",
        &|| false,
    )
    .unwrap();

    assert_eq!(u16::from_le_bytes(output[2..4].try_into().unwrap()), 3);
    assert_eq!(&output[4..original.len()], &original[4..]);
    assert_eq!(output.len(), original.len() + 12);
    assert_eq!(&output[28..30], &593_u16.to_le_bytes());
    assert_eq!(&output[30..32], &7_u16.to_le_bytes());
    assert_eq!(&output[32..36], &[1, 4, 9, 0]);
    assert_eq!(&output[36..40], &[0; 4]);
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
        "99: { Id: 98, ItemId: 1 }",
        "2: { ItemId: 1 }\n2: { ItemId: 2 }",
        "2: {}",
        "2: { UnknownField: 1 }",
        "2: { Type: 256 }",
        "2: { Type: Unknown }",
        "2: { Id: 7, ItemId: 1 }",
        "2: { Id: 2 }",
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
