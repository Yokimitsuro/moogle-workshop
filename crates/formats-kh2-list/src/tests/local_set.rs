//! Starting maps.

use std::cell::Cell;

use crate::{ListPatchError, MAX_PATCH_BYTES, MAX_TABLE_BYTES, patch_local_set_table};

fn local_set_table() -> Vec<u8> {
    vec![1, 0, 0, 0, 2, 0, 0, 0, 0x33, 0, 9, 0, 0x40, 0, 0x10, 0]
}

#[test]
fn updates_existing_and_appends_new_ids_in_numeric_order() {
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
fn rejects_malformed_tables_and_edits() {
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
fn is_bounded_and_cancellable_without_mutating_input() {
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
