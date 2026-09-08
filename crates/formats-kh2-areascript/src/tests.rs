use super::*;

const CORPUS: &[u8] = br#"Program 0x10

Program 0x11
Party DEFAULT

Program 0x12
Bgm Default Default

Program 0x13
Layout "menu/%s/jiminy.bar"

Program 0x14
MapScript 4

Program 0x15
AreaSettings 0 -1
    SetProgressFlag 0x409
    SetEvent "999" Type 66
    SetPartyMenu 0

Program 0x16
AreaSettings 0 -1
    SetJump Type 2 World HB Area 0 Entrance 0 LocalSet 151 FadeType 1
"#;

#[test]
fn compiles_observed_command_layout_exactly() {
    let expected = [
        0x10, 0x00, 0x04, 0x00, 0x11, 0x00, 0x0c, 0x00, 0x0f, 0x00, 0x01, 0x00, 0x01, 0x00, 0x00,
        0x00, 0x12, 0x00, 0x0c, 0x00, 0x10, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x13, 0x00,
        0x28, 0x00, 0x16, 0x00, 0x08, 0x00, b'm', b'e', b'n', b'u', b'/', b'%', b's', b'/', b'j',
        b'i', b'm', b'i', b'n', b'y', b'.', b'b', b'a', b'r', 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0x14, 0x00, 0x0c, 0x00, 0x0a, 0x00, 0x01, 0x00, 0x04, 0x00, 0x00, 0x00, 0x15, 0x00,
        0x1c, 0x00, 0x0c, 0x00, 0x05, 0x00, 0x00, 0x00, 0xff, 0xff, 0x02, 0x00, 0x09, 0x04, 0x00,
        0x00, 0x42, 0x00, b'9', b'9', b'9', 0, 0x07, 0x00, 0x00, 0x00, 0x16, 0x00, 0x1c, 0x00,
        0x0c, 0x00, 0x05, 0x00, 0x00, 0x00, 0xff, 0xff, 0x01, 0x00, 0x00, 0x00, 0x02, 0x00, 0x04,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x97, 0x00, 0x01, 0x00, 0xff, 0xff, 0x00, 0x00,
    ];
    assert_eq!(compile_area_script(CORPUS, &|| false).unwrap(), expected);
}

#[test]
fn patch_preserves_order_and_opaque_undeclared_programs() {
    let original = [
        1, 0, 8, 0, 0xaa, 0xbb, 0xcc, 0xdd, 2, 0, 4, 0, 0xff, 0xff, 0, 0,
    ];
    let patch = b"Program 2\nMapScript 9\n\nProgram 3\nBgm Default Default\n";
    let output = patch_area_script(&original, &[patch], &|| false).unwrap();
    assert_eq!(&output[..8], &original[..8]);
    assert_eq!(u16::from_le_bytes([output[8], output[9]]), 2);
    assert_eq!(u16::from_le_bytes([output[20], output[21]]), 3);
}

#[test]
fn later_sources_win_for_the_same_program() {
    let original = [1, 0, 4, 0, 0xff, 0xff, 0, 0];
    let first = b"Program 1\nMapScript 3\n";
    let second = b"Program 1\nMapScript 7\n";
    let output = patch_area_script(&original, &[first, second], &|| false).unwrap();
    assert_eq!(&output[8..12], &[7, 0, 0, 0]);
}

#[test]
fn compiles_additional_observed_commands() {
    let source = br#"Program 0x4B
Party NO_FRIEND
Mission 0xEC "HB01_MS601"
BattleLevel 80
Unk1d 4
Spawn "b_60"

Program 0x1303
Bgm 188 188
Capacity 60
StatusFlag3
AreaSettings 0 -1
 SetUnk05 0x2
 SetEvent "cz01" Type 3
 SetInventory 593
"#;
    let bytes = compile_area_script(source, &|| false).unwrap();
    assert!(bytes.windows(4).any(|window| window == [0x15, 0, 9, 0]));
    assert!(bytes.windows(4).any(|window| window == [0xbc, 0, 0xbc, 0]));
    assert!(bytes.windows(4).any(|window| window == [0x14, 0, 0, 0]));
    assert!(bytes.windows(4).any(|window| window == [0x06, 0, 1, 0]));
}

#[test]
fn unknown_or_malformed_input_fails_closed() {
    assert!(matches!(
        compile_area_script(b"Program 1\nUnknown 2\n", &|| false),
        Err(AreaScriptError::InvalidSource { .. })
    ));
    assert_eq!(
        patch_area_script(&[1, 0, 20, 0, 0xff, 0xff, 0, 0], &[], &|| false),
        Err(AreaScriptError::InvalidBinary("truncated program"))
    );
    assert_eq!(
        compile_area_script(CORPUS, &|| true),
        Err(AreaScriptError::Cancelled)
    );
}
