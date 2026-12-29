//! Battle commands.

use std::cell::Cell;

use crate::{ListPatchError, MAX_PATCH_BYTES, MAX_TABLE_BYTES, patch_command_table};

fn command_table() -> Vec<u8> {
    let mut table = vec![0; 8 + 2 * 48];
    table[..4].copy_from_slice(&2_u32.to_le_bytes());
    table[4..8].copy_from_slice(&2_u32.to_le_bytes());
    table[8..10].copy_from_slice(&1_u16.to_le_bytes());
    table[10..12].copy_from_slice(&2_u16.to_le_bytes());
    table[12..14].copy_from_slice(&(-3_i16).to_le_bytes());
    table[14] = (-2_i8) as u8;
    table[15] = 7;
    table[16..20].copy_from_slice(&99_i32.to_le_bytes());
    table[20..24].copy_from_slice(&0x20_u32.to_le_bytes());
    table[24..28].copy_from_slice(&1.5_f32.to_le_bytes());
    table[55] = 0xA5;
    table[56..58].copy_from_slice(&3_u16.to_le_bytes());
    table[58..104].fill(0xB6);
    table
}

#[test]
fn preserves_partial_records_and_appends_new_ids() {
    let original = command_table();
    let output = patch_command_table(
        &original,
        br#"
- Id: 1
  SubMenu: -4
  MessageId: -2
  Flags: Cursor, InBattleOnly
  Range: -1
- Id: 2
  Execute: 3
  Argument: -5
  CmdIcon: 4
  Priority: 100
  DisableForm: 63552
  Group: 2
"#,
        &|| false,
    )
    .unwrap();

    assert_eq!(u32::from_le_bytes(output[4..8].try_into().unwrap()), 3);
    assert_eq!(u16::from_le_bytes(output[10..12].try_into().unwrap()), 2);
    assert_eq!(i16::from_le_bytes(output[12..14].try_into().unwrap()), -3);
    assert_eq!(output[14], (-4_i8) as u8);
    assert_eq!(output[15], 7);
    assert_eq!(i32::from_le_bytes(output[16..20].try_into().unwrap()), -2);
    assert_eq!(
        u32::from_le_bytes(output[20..24].try_into().unwrap()),
        0x1_0001
    );
    assert_eq!(f32::from_le_bytes(output[24..28].try_into().unwrap()), -1.0);
    assert_eq!(output[55], 0xA5);
    assert_eq!(&output[56..104], &original[56..104]);
    assert_eq!(u16::from_le_bytes(output[104..106].try_into().unwrap()), 2);
    assert_eq!(u16::from_le_bytes(output[106..108].try_into().unwrap()), 3);
    assert_eq!(i16::from_le_bytes(output[108..110].try_into().unwrap()), -5);
    assert_eq!(output[111], 4);
    assert_eq!(output[134], 100);
    assert_eq!(
        u16::from_le_bytes(output[148..150].try_into().unwrap()),
        63552
    );
    assert_eq!(output[150], 2);
    assert_eq!(original, command_table());
}

#[test]
fn rejects_malformed_tables_and_edits() {
    let original = command_table();
    for length in 0..original.len() {
        assert!(
            patch_command_table(&original[..length], b"- { Id: 1, Cost: 2 }", &|| false).is_err()
        );
    }
    let mut wrong_type = original.clone();
    wrong_type[0] = 3;
    assert!(patch_command_table(&wrong_type, b"- { Id: 1, Cost: 2 }", &|| false).is_err());
    let mut duplicate = original.clone();
    duplicate[56..58].copy_from_slice(&1_u16.to_le_bytes());
    assert!(patch_command_table(&duplicate, b"- { Id: 1, Cost: 2 }", &|| false).is_err());
    let mut trailing = original.clone();
    trailing.push(0);
    assert!(patch_command_table(&trailing, b"- { Id: 1, Cost: 2 }", &|| false).is_err());
    for yaml in [
        "[]",
        "- { Id: 1 }",
        "- { Id: 1, Unknown: 2 }",
        "- { Id: 1, Cost: 2 }\n- { Id: 1, Cost: 3 }",
        "- { Id: 1, Flags: UnknownFlag }",
        "- { Id: 1, Flags: -1 }",
        "- { Id: 1, Range: .nan }",
        "- { Id: 65536, Cost: 2 }",
        "- { Id: 1, Cost: 256 }",
    ] {
        assert!(
            patch_command_table(&original, yaml.as_bytes(), &|| false).is_err(),
            "accepted {yaml}"
        );
    }
}

#[test]
fn is_bounded_and_cancellable_without_mutating_input() {
    let original = command_table();
    let yaml = b"- { Id: 1, Flags: [Cursor, Land] }";
    assert!(matches!(
        patch_command_table(&vec![0; MAX_TABLE_BYTES + 1], yaml, &|| false),
        Err(ListPatchError::TableTooLarge)
    ));
    assert!(matches!(
        patch_command_table(&original, &vec![b' '; MAX_PATCH_BYTES + 1], &|| false),
        Err(ListPatchError::PatchTooLarge)
    ));
    let complete_calls = Cell::new(0);
    patch_command_table(&original, yaml, &|| {
        complete_calls.set(complete_calls.get() + 1);
        false
    })
    .unwrap();
    for stop in 1..=complete_calls.get() {
        let calls = Cell::new(0);
        assert!(matches!(
            patch_command_table(&original, yaml, &|| {
                calls.set(calls.get() + 1);
                calls.get() == stop
            }),
            Err(ListPatchError::Cancelled)
        ));
        assert_eq!(original, command_table());
    }
}

#[test]
fn accepts_names_and_empty_values() {
    let yaml = br#"
- Id: 1
  CmdIcon: Magic
  CmdCamera: null
  CmdReceiver: Both
  CmdAction: Idle
"#;
    let mut original = command_table();
    original[8 + 29] = 3;
    let output = patch_command_table(&original, yaml, &|| false).unwrap();
    assert_eq!(output[8 + 7], 2);
    assert_eq!(output[8 + 29], 0);
    assert_eq!(output[8 + 31], 2);
    assert_eq!(output[8 + 37], 1);
    for yaml in ["- { Id: 1, CmdIcon: Unknown }", "- { Id: 1, CmdIcon: 256 }"] {
        assert!(patch_command_table(&original, yaml.as_bytes(), &|| false).is_err());
    }
}
