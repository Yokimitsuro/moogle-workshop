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

fn assert_single_command(source: &str, opcode: u16, payload: &[u8]) {
    let source = format!("Program 1\n{source}\n");
    let programs = source::compile(source.as_bytes(), &|| false).unwrap();
    assert_eq!(programs.len(), 1, "{source}");
    let mut expected = Vec::with_capacity(4 + payload.len());
    expected.extend_from_slice(&opcode.to_le_bytes());
    expected.extend_from_slice(&(u16::try_from(payload.len() / 4).unwrap()).to_le_bytes());
    expected.extend_from_slice(payload);
    assert_eq!(programs[0].body, expected, "{source}");
}

#[test]
fn compiles_every_simple_command_with_exact_binary_layout() {
    let cases: &[(&str, u16, &[u8])] = &[
        ("Spawn \"AB\"", 0x00, &[b'A', b'B', 0, 0]),
        (
            "MapVisibility 0xffffffff -2",
            0x01,
            &[0xff, 0xff, 0xff, 0xff, 0xfe, 0xff, 0xff, 0xff],
        ),
        (
            "RandomSpawn \"a\" \"bcde\"",
            0x02,
            &[b'a', 0, 0, 0, b'b', b'c', b'd', b'e'],
        ),
        (
            "CasualSpawn -3 \"x\"",
            0x03,
            &[0xfd, 0xff, 0xff, 0xff, b'x', 0, 0, 0],
        ),
        ("Capacity 0x80000000", 0x04, &[0, 0, 0, 0x80]),
        ("AllocEnemy 1", 0x05, &[1, 0, 0, 0]),
        ("Unk06 2", 0x06, &[2, 0, 0, 0]),
        ("Unk07 3", 0x07, &[3, 0, 0, 0]),
        ("SpawnAlt \"alt\"", 0x09, &[b'a', b'l', b't', 0]),
        ("MapScript -4", 0x0a, &[0xfc, 0xff, 0xff, 0xff]),
        (
            "BarrierFlag 0x7fffffff 0x80000000",
            0x0b,
            &[0xff, 0xff, 0xff, 0x7f, 0, 0, 0, 0x80],
        ),
        ("Unk0e 5", 0x0e, &[5, 0, 0, 0]),
        ("Party W_FRIEND_ONLY", 0x0f, &[5, 0, 0, 0]),
        ("Bgm -1 456", 0x10, &[0xff, 0xff, 0xc8, 0x01]),
        ("MsgWall 0xffffffff", 0x11, &[0xff, 0xff, 0xff, 0xff]),
        ("AllocPacket 6", 0x12, &[6, 0, 0, 0]),
        ("Camera 3", 0x13, &[3, 0, 0, 0]),
        ("StatusFlag3", 0x14, &[]),
        (
            "Mission 0x1234 \"MISSION\"",
            0x15,
            &[
                0x34, 0x12, 0, 0, b'M', b'I', b'S', b'S', b'I', b'O', b'N', 0, 0, 0, 0, 0, 0, 0, 0,
                0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            ],
        ),
        (
            "Layout \"menu/%s/x.bar\"",
            0x16,
            &[
                b'm', b'e', b'n', b'u', b'/', b'%', b's', b'/', b'x', b'.', b'b', b'a', b'r', 0, 0,
                0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            ],
        ),
        ("StatusFlag5", 0x17, &[]),
        ("AllocEffect 7 8", 0x18, &[7, 0, 0, 0, 8, 0, 0, 0]),
        ("Progress 9", 0x19, &[9, 0, 0, 0]),
        ("VisibilityOn 10", 0x1a, &[10, 0, 0, 0]),
        ("VisibilityOff 11", 0x1b, &[11, 0, 0, 0]),
        ("Unk1d 12", 0x1d, &[12, 0, 0, 0]),
        ("BattleLevel 13", 0x1e, &[13, 0, 0, 0]),
        ("Unk1f \"g\"", 0x1f, &[b'g', 0, 0, 0]),
    ];
    for (source, opcode, payload) in cases {
        assert_single_command(source, *opcode, payload);
    }

    for (index, name) in [
        "NO_FRIEND",
        "DEFAULT",
        "W_FRIEND",
        "W_FRIEND_IN",
        "W_FRIEND_FIX",
        "W_FRIEND_ONLY",
        "DONALD_ONLY",
    ]
    .iter()
    .enumerate()
    {
        assert_single_command(
            &format!("Party {name}"),
            0x0f,
            &[u8::try_from(index).unwrap(), 0, 0, 0],
        );
    }
}

#[test]
fn canonical_command_names_match_legacy_aliases() {
    for (canonical, legacy) in [
        ("EnemyHistoryDepth 2", "Unk06 2"),
        ("GimmickHistoryDepth 3", "Unk07 3"),
        ("NaviMap 5", "Unk0e 5"),
        ("Bar \"menu/%s/x.bar\"", "Layout \"menu/%s/x.bar\""),
        ("Recov 12", "Unk1d 12"),
        ("Gacha \"g\"", "Unk1f \"g\""),
    ] {
        let canonical = format!("Program 1\n{canonical}\n");
        let legacy = format!("Program 1\n{legacy}\n");
        assert_eq!(
            compile_area_script(canonical.as_bytes(), &|| false).unwrap(),
            compile_area_script(legacy.as_bytes(), &|| false).unwrap()
        );
    }
}

#[test]
fn compiles_all_area_settings_with_exact_binary_layout() {
    let source = br#"Program 1
AreaSettings -2 -1
 SetEvent "E" Type -2
 SetJump Type -1 World hb Area -2 Entrance 3 LocalSet 4 FadeType -1
 SetProgressFlag -2
 SetMenuFlag 3
 SetMember 4
 SetUnk05 5
 SetInventory -1 0x80000000 7
 SetPartyMenu 2
 SetUnkFlag
 SetUnkFlag
"#;
    let programs = source::compile(source, &|| false).unwrap();
    assert_eq!(
        programs[0].body,
        [
            0x0c, 0, 0x11, 0, 0xfe, 0xff, 0xff, 0xff, 0, 0, 0xfe, 0xff, b'E', 0, 0, 0, 1, 0, 0, 0,
            0xff, 0xff, 4, 0, 0xfe, 0xff, 3, 0, 4, 0, 0xff, 0xff, 2, 0, 0xfe, 0xff, 3, 0, 3, 0, 4,
            0, 4, 0, 5, 0, 5, 0, 6, 0, 3, 0, 0xff, 0xff, 0xff, 0xff, 0, 0, 0, 0x80, 7, 0, 0, 0, 7,
            0, 2, 0, 8, 0, 8, 0,
        ]
    );
}

#[test]
fn set_jump_accepts_named_options_in_any_order_and_defaults_omitted_values() {
    let source = br#"Program 1
AreaSettings 0 0
 SetJump World HB Type 2 FadeType 1
"#;
    let programs = source::compile(source, &|| false).unwrap();
    assert_eq!(
        programs[0].body,
        [
            0x0c, 0, 5, 0, 0, 0, 0, 0, 1, 0, 0, 0, 2, 0, 4, 0, 0, 0, 0, 0, 0, 0, 1, 0,
        ]
    );
}

#[test]
fn set_jump_rejects_duplicate_unknown_and_unpaired_options() {
    for source in [
        "Program 1\nAreaSettings 0 0\n SetJump Type 1 Type 2\n",
        "Program 1\nAreaSettings 0 0\n SetJump Unknown 1\n",
        "Program 1\nAreaSettings 0 0\n SetJump Type\n",
    ] {
        assert!(
            matches!(
                compile_area_script(source.as_bytes(), &|| false),
                Err(AreaScriptError::InvalidSource { .. })
            ),
            "{source}"
        );
    }
}

#[test]
fn compiles_if_blocks_and_keeps_following_commands_at_root() {
    let source = br#"Program 1
If Entrance -1
 Mission 7 "M"
 Spawn "a"
If Entrance 2
 StatusFlag5
Capacity 3
"#;
    let programs = source::compile(source, &|| false).unwrap();
    let mut expected = vec![
        0x1c, 0, 0x0d, 0, 0xff, 0xff, 0xff, 0xff, 0x15, 0, 9, 0, 7, 0, 0, 0, b'M',
    ];
    expected.extend_from_slice(&[0; 31]);
    expected.extend_from_slice(&[
        0, 0, 1, 0, b'a', 0, 0, 0, 0x1c, 0, 2, 0, 2, 0, 0, 0, 0x17, 0, 0, 0, 4, 0, 1, 0, 3, 0, 0, 0,
    ]);
    assert_eq!(programs[0].body, expected);
}

#[test]
fn malformed_blocks_and_unaligned_settings_fail_closed() {
    assert!(matches!(
        compile_area_script(b"Program 1\nIf 2\n", &|| false),
        Err(AreaScriptError::InvalidSource { .. })
    ));
    assert!(matches!(
        compile_area_script(b"Program 1\n If Entrance 2\n", &|| false),
        Err(AreaScriptError::InvalidSource { .. })
    ));
    assert!(matches!(
        compile_area_script(b"Program 1\nAreaSettings 0 -1\n SetUnkFlag\n", &|| false),
        Err(AreaScriptError::InvalidSource { .. })
    ));
    assert!(matches!(
        compile_area_script(b"Program 1\nMapScript 2147483648\n", &|| false),
        Err(AreaScriptError::InvalidSource { .. })
    ));
}

#[test]
fn accepts_indented_programs_inline_comments_and_hashes_in_strings() {
    let source = br##"  Program 0x123 # program comment
Spawn "#" # command comment
"##;
    let programs = source::compile(source, &|| false).unwrap();
    assert_eq!(programs[0].id, 0x123);
    assert_eq!(programs[0].body, [0, 0, 1, 0, b'#', 0, 0, 0]);
}
