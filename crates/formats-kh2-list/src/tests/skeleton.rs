//! Bones for the weapons.

use std::cell::Cell;

use crate::{ListPatchError, MAX_PATCH_BYTES, MAX_TABLE_BYTES, patch_skeleton_table};

fn skeleton_table() -> Vec<u8> {
    let mut table = Vec::new();
    table.extend_from_slice(&1_u32.to_le_bytes());
    table.extend_from_slice(&2_u32.to_le_bytes());
    table.extend_from_slice(&1_u32.to_le_bytes());
    table.extend_from_slice(&178_u16.to_le_bytes());
    table.extend_from_slice(&86_u16.to_le_bytes());
    table.extend_from_slice(&3_u32.to_le_bytes());
    table.extend_from_slice(&44_u16.to_le_bytes());
    table.extend_from_slice(&55_u16.to_le_bytes());
    table
}

#[test]
fn preserves_partial_records_and_appends_complete_ids() {
    let original = skeleton_table();
    let output = patch_skeleton_table(
        &original,
        b"- { CharacterId: 1, Bone2: 99 }\n- { CharacterId: 2, Bone1: 10, Bone2: 20 }",
        &|| false,
    )
    .unwrap();

    assert_eq!(u32::from_le_bytes(output[4..8].try_into().unwrap()), 3);
    assert_eq!(u32::from_le_bytes(output[8..12].try_into().unwrap()), 1);
    assert_eq!(u16::from_le_bytes(output[12..14].try_into().unwrap()), 178);
    assert_eq!(u16::from_le_bytes(output[14..16].try_into().unwrap()), 99);
    assert_eq!(&output[16..24], &original[16..24]);
    assert_eq!(u32::from_le_bytes(output[24..28].try_into().unwrap()), 2);
    assert_eq!(u16::from_le_bytes(output[28..30].try_into().unwrap()), 10);
    assert_eq!(u16::from_le_bytes(output[30..32].try_into().unwrap()), 20);
    assert_eq!(original, skeleton_table());
}

#[test]
fn rejects_malformed_tables_and_edits() {
    let original = skeleton_table();
    for length in 0..original.len() {
        assert!(
            patch_skeleton_table(
                &original[..length],
                b"- { CharacterId: 1, Bone1: 2 }",
                &|| false
            )
            .is_err()
        );
    }
    let mut wrong_type = original.clone();
    wrong_type[0] = 2;
    assert!(
        patch_skeleton_table(&wrong_type, b"- { CharacterId: 1, Bone1: 2 }", &|| false).is_err()
    );
    let mut duplicate = original.clone();
    duplicate[16..20].copy_from_slice(&1_u32.to_le_bytes());
    assert!(
        patch_skeleton_table(&duplicate, b"- { CharacterId: 1, Bone1: 2 }", &|| false).is_err()
    );
    let mut trailing = original.clone();
    trailing.push(0);
    assert!(patch_skeleton_table(&trailing, b"- { CharacterId: 1, Bone1: 2 }", &|| false).is_err());
    for yaml in [
        "[]",
        "- { CharacterId: 1 }",
        "- { CharacterId: 1, Bone1: 2, Unknown: 3 }",
        "- { CharacterId: 1, Bone1: 2 }\n- { CharacterId: 1, Bone2: 3 }",
        "- { CharacterId: 2, Bone1: 2 }",
        "- { CharacterId: 2, Bone2: 3 }",
        "- { CharacterId: 4294967296, Bone1: 2 }",
        "- { CharacterId: 1, Bone1: 65536 }",
    ] {
        assert!(
            patch_skeleton_table(&original, yaml.as_bytes(), &|| false).is_err(),
            "accepted {yaml}"
        );
    }
}

#[test]
fn is_bounded_and_cancellable_without_mutating_input() {
    let original = skeleton_table();
    let yaml = b"- { CharacterId: 1, Bone1: 2 }";
    assert!(matches!(
        patch_skeleton_table(&vec![0; MAX_TABLE_BYTES + 1], yaml, &|| false),
        Err(ListPatchError::TableTooLarge)
    ));
    assert!(matches!(
        patch_skeleton_table(&original, &vec![b' '; MAX_PATCH_BYTES + 1], &|| false),
        Err(ListPatchError::PatchTooLarge)
    ));
    let complete_calls = Cell::new(0);
    patch_skeleton_table(&original, yaml, &|| {
        complete_calls.set(complete_calls.get() + 1);
        false
    })
    .unwrap();
    for stop in 1..=complete_calls.get() {
        let calls = Cell::new(0);
        assert!(matches!(
            patch_skeleton_table(&original, yaml, &|| {
                calls.set(calls.get() + 1);
                calls.get() == stop
            }),
            Err(ListPatchError::Cancelled)
        ));
        assert_eq!(original, skeleton_table());
    }
}
