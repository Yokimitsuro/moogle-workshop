//! Objects.

use std::cell::Cell;

use crate::{ListPatchError, MAX_PATCH_BYTES, MAX_TABLE_BYTES, patch_object_entry_table};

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
fn updates_partial_fields_and_appends_new_ids() {
    let mut original = object_table();
    original[200..].copy_from_slice(&[0x83, 0x10, 0x02, 0xE7, 0x40, 0x55, 0xA1, 0x0C]);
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
    assert_eq!(&output[296..], &original[200..]);
    assert_eq!(
        &original[200..],
        &[0x83, 0x10, 0x02, 0xE7, 0x40, 0x55, 0xA1, 0x0C]
    );
}

#[test]
fn rejects_invalid_tables_and_edits() {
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
fn is_bounded_and_cancellable_without_mutating_input() {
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

#[test]
fn accepts_the_two_ways_of_naming_the_fields() {
    let entry = |yaml: &[u8]| {
        let output = patch_object_entry_table(&object_table(), yaml, &|| false).unwrap();
        output[8..104].to_vec()
    };
    let long = entry(
        b"1: { ObjectType: BOSS, ObjectSubtype: 3, Flags: 0, ObjectTargetType: S, ObjectShadowSize: LargeShadow, ObjectForm: Default, SpawnObject1: 7, SpawnObject4: 9, Before: true, Hift: true }",
    );
    let short = entry(
        b"1: { ObjectType: 3, SubType: 3, Flag: 0x82, TargetType: 1, ShadowSize: 3, CommandMenuOption: 11, SpawnObject1: 7, SpawnObject4: 9, Padding: 0 }",
    );
    assert_eq!(long, short);
    assert_eq!(&long[4..6], &[3, 3]);
    assert_eq!(&long[72..75], &[0x82, 0, 1]);
    assert_eq!(&long[86..96], &[3, 11, 7, 0, 0, 0, 0, 0, 9, 0]);
}
