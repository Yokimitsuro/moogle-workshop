use super::*;
use crate::list::read_u32;
use std::cell::Cell;

fn golden() -> Vec<u8> {
    // Header + two sorted directory entries + "ABC" and "xyz".
    vec![
        1, 0, 0, 0, 2, 0, 0, 0, 0x10, 0, 0, 0, 24, 0, 0, 0, 0x20, 0, 0, 0, 28, 0, 0, 0, 0x2e, 0x2f,
        0x30, 0, 0xb1, 0xb2, 0xb3, 0,
    ]
}

#[test]
fn replaces_and_adds_messages_in_sorted_canonical_order() {
    let output = patch_system_messages(
        &golden(),
        b"- id: 0x10\n  en: 'Hello!'\n  sp: 'Hola!'\n- id: 24\n  en: 'New'\n",
        MessageLanguage::English,
        &|| false,
    )
    .unwrap();
    assert_eq!(read_u32(&output, 0).unwrap(), 1);
    assert_eq!(read_u32(&output, 4).unwrap(), 3);
    assert_eq!(read_u32(&output, 8).unwrap(), 0x10);
    assert_eq!(read_u32(&output, 16).unwrap(), 24);
    assert_eq!(read_u32(&output, 24).unwrap(), 0x20);
    let reparsed = list::read(&output, MessageLanguage::English, &|| false).unwrap();
    assert_eq!(reparsed[&0x10], vec![0x35, 0x9e, 0xa5, 0xa5, 0xa8, 0x48, 0]);
    assert_eq!(reparsed[&24], vec![0x3b, 0x9e, 0xb0, 0]);
    assert_eq!(reparsed[&0x20], vec![0xb1, 0xb2, 0xb3, 0]);
}

#[test]
fn selects_language_and_encodes_documented_commands() {
    let output = patch_system_messages(
        &golden(),
        "- id: 16\n  en: ignored\n  sp: \"¡Sí!{:color #11223344}{:position -2,300}\"\n".as_bytes(),
        MessageLanguage::Spanish,
        &|| false,
    )
    .unwrap();
    let messages = list::read(&output, MessageLanguage::Spanish, &|| false).unwrap();
    assert_eq!(
        messages[&16],
        vec![
            0xe5, 0x40, 0xc0, 0x48, 0x07, 0x11, 0x22, 0x33, 0x44, 0x11, 0xfe, 0xff, 0x2c, 0x01, 0
        ]
    );
}

#[test]
fn encodes_icons_and_rejects_unknown_icons() {
    let output = patch_system_messages(
        &golden(),
        b"- id: 16\n  en: '{:icon dynamic-cross}{:icon dynamic-l1}{:icon dynamic-right-analog-right}'\n",
        MessageLanguage::English,
        &|| false,
    )
    .unwrap();
    let messages = list::read(&output, MessageLanguage::English, &|| false).unwrap();
    assert_eq!(messages[&16], vec![0x09, 218, 0x09, 224, 0x09, 249, 0]);

    assert!(matches!(
        patch_system_messages(
            &golden(),
            b"- id: 16\n  en: '{:icon unknown}'\n",
            MessageLanguage::English,
            &|| false
        ),
        Err(MessagePatchError::UnsupportedText(_))
    ));
}

#[test]
fn encodes_documented_international_symbols() {
    let output = patch_system_messages(
        &golden(),
        "- id: 16\n  en: '+−ₓ&®'\n".as_bytes(),
        MessageLanguage::English,
        &|| false,
    )
    .unwrap();
    let messages = list::read(&output, MessageLanguage::English, &|| false).unwrap();
    assert_eq!(messages[&16], vec![0x2b, 0x2c, 0x2d, 0x86, 0x88, 0]);
}

#[test]
fn accepts_a_single_utf8_bom_at_the_start_of_a_patch() {
    let mut patch = vec![0xef, 0xbb, 0xbf];
    patch.extend_from_slice(b"- id: 16\r\n  en: 'BOM'\r\n");
    let output =
        patch_system_messages(&golden(), &patch, MessageLanguage::English, &|| false).unwrap();
    let messages = list::read(&output, MessageLanguage::English, &|| false).unwrap();
    assert_eq!(messages[&16], vec![0x2f, 0x3c, 0x3a, 0]);
}

#[test]
fn validates_complete_raw_command_sequences() {
    let output = patch_system_messages(
        &golden(),
        b"- id: 16\n  en: '{:unk 08}{:unk 02}{:unk 00}{:unk 06}Ready?{:unk 15}{:unk 00}{:unk 13}Yes'\n",
        MessageLanguage::English,
        &|| false,
    )
    .unwrap();
    let messages = list::read(&output, MessageLanguage::English, &|| false).unwrap();
    assert_eq!(&messages[&16][..4], &[0x08, 0x02, 0x00, 0x06]);
    assert!(
        messages[&16]
            .windows(3)
            .any(|bytes| bytes == [0x15, 0x00, 0x13])
    );

    for text in ["{:unk 00}hidden", "{:unk 08}{:unk 01}"] {
        let patch = format!("- id: 16\n  en: '{text}'\n");
        assert!(matches!(
            patch_system_messages(
                &golden(),
                patch.as_bytes(),
                MessageLanguage::English,
                &|| false
            ),
            Err(MessagePatchError::UnsupportedText(_))
        ));
    }
}

#[test]
fn waits_and_colours_of_the_world_have_values() {
    let output = patch_system_messages(
        &golden(),
        b"- id: 16\n  en: old\n  en: 'A{:theme 0A}{:delay C8 00}{:CC 00}{:delayandfade 07 B4}'\n",
        MessageLanguage::English,
        &|| false,
    )
    .unwrap();
    let messages = list::read(&output, MessageLanguage::English, &|| false).unwrap();
    assert_eq!(
        messages[&16],
        [0x2e, 0x04, 0x0a, 0x14, 0xc8, 0, 0x17, 0x07, 0xb4, 0]
    );
}

#[test]
fn a_zero_can_be_the_value_of_a_command() {
    let mut original = golden();
    // Commands 0x06 and 0x04 with the value zero, and then a letter.
    original[24..32].copy_from_slice(&[0x06, 0, 0x2e, 0, 0x04, 0, 0x2f, 0]);
    let output = patch_system_messages(
        &original,
        b"- id: 24\n  en: '{:unk06 02}A{:unk0d }'\n",
        MessageLanguage::English,
        &|| false,
    )
    .unwrap();
    let messages = list::read(&output, MessageLanguage::English, &|| false).unwrap();
    assert_eq!(messages[&0x10], [0x06, 0, 0x2e, 0]);
    assert_eq!(messages[&0x20], [0x04, 0, 0x2f, 0]);
    assert_eq!(messages[&24], [0x06, 0x02, 0x2e, 0x0d, 0]);
}

#[test]
fn letters_that_the_game_does_not_have_use_a_similar_one() {
    let patch = |text: &str| {
        let yaml = format!("- id: 16\n  en: \"{text}\"\n");
        patch_system_messages(
            &golden(),
            yaml.as_bytes(),
            MessageLanguage::English,
            &|| false,
        )
    };
    assert_eq!(patch("„A“\\t\\u200b‘B").unwrap(), patch("“A“ ‛B").unwrap());
    assert!(patch("漢").is_err());
}

#[test]
fn roman_numerals_are_one_letter() {
    let patch = |text: &str, language| {
        let yaml = format!("- id: 16\n  uk: other\n  en: '{text}'\n  jp: '{text}'\n");
        patch_system_messages(&golden(), yaml.as_bytes(), language, &|| false)
    };
    let output = patch("{I}{X}{XIII}{XI}{XII}œ", MessageLanguage::English).unwrap();
    let messages = list::read(&output, MessageLanguage::English, &|| false).unwrap();
    assert_eq!(messages[&16], [0x74, 0x7d, 0x7e, 0x84, 0x85, 0xb5, 0]);
    assert!(patch("{XIV}", MessageLanguage::English).is_err());
    assert!(patch("{XIII}", MessageLanguage::Japanese).is_err());
}

#[test]
fn the_last_text_of_a_repeated_id_is_used() {
    let patch = |yaml: &str| {
        patch_system_messages(
            &golden(),
            yaml.as_bytes(),
            MessageLanguage::English,
            &|| false,
        )
        .unwrap()
    };
    assert_eq!(
        patch("- id: 16\n  en: a\n- id: 0x10\n  en: b\n"),
        patch("- id: 16\n  en: b\n")
    );
}

#[test]
fn rejects_truncation_offsets_overlap_and_unterminated_commands() {
    for length in 0..golden().len() {
        assert!(list::read(&golden()[..length], MessageLanguage::English, &|| false).is_err());
    }
    let mut offset_into_directory = golden();
    offset_into_directory[12..16].copy_from_slice(&8_u32.to_le_bytes());
    assert!(list::read(&offset_into_directory, MessageLanguage::English, &|| false).is_err());

    // The second message can be the end of the first one, but not start inside a command.
    let mut overlap = golden();
    overlap[20..24].copy_from_slice(&25_u32.to_le_bytes());
    let messages = list::read(&overlap, MessageLanguage::English, &|| false).unwrap();
    assert_eq!(messages[&0x20], vec![0x2f, 0x30, 0]);
    overlap[24] = 0x08;
    assert!(matches!(
        list::read(&overlap, MessageLanguage::English, &|| false),
        Err(MessagePatchError::InvalidFile("overlapping messages"))
    ));
    assert!(
        patch_system_messages(
            &golden(),
            b"- id: 16\n  en: '{:color #1234}'\n",
            MessageLanguage::English,
            &|| false
        )
        .is_err()
    );
}

#[test]
fn rejects_oversized_and_missing_language_patches() {
    for yaml in ["- id: -1\n  en: a\n", "- id: 16\n  jp: a\n", "[]\n"] {
        assert!(
            patch_system_messages(
                &golden(),
                yaml.as_bytes(),
                MessageLanguage::English,
                &|| false
            )
            .is_err(),
            "accepted {yaml}"
        );
    }
    assert!(matches!(
        patch_system_messages(
            &golden(),
            &vec![b' '; MAX_PATCH_BYTES + 1],
            MessageLanguage::English,
            &|| false
        ),
        Err(MessagePatchError::PatchTooLarge)
    ));
}

#[test]
fn patches_japanese_system_messages_and_preserves_double_byte_commands() {
    let mut japanese = vec![1, 0, 0, 0, 2, 0, 0, 0];
    japanese.extend(0x10_u32.to_le_bytes());
    japanese.extend(24_u32.to_le_bytes());
    japanese.extend(0x20_u32.to_le_bytes());
    japanese.extend(27_u32.to_le_bytes());
    japanese.extend([0x1b, 0x00, 0x00]);
    japanese.extend([0x1e, 0x40, 0x1f, 0xc7, 0x1f, 0xc8, 0x1f, 0xdf, 0x00]);

    let output = patch_system_messages(
        &japanese,
        "- id: 16\n  jp: ロビー珍何係\n".as_bytes(),
        MessageLanguage::Japanese,
        &|| false,
    )
    .unwrap();
    let messages = list::read(&output, MessageLanguage::Japanese, &|| false).unwrap();
    assert_eq!(
        messages[&0x10],
        vec![
            0x19, 0x0a, 0x19, 0x1e, 0x55, 0x1a, 0x00, 0x1b, 0x00, 0x1c, 0x00, 0x00
        ]
    );
    assert_eq!(
        messages[&0x20],
        vec![0x1e, 0x40, 0x1f, 0xc7, 0x1f, 0xc8, 0x1f, 0xdf, 0x00]
    );
}

#[test]
fn cancellation_never_mutates_the_input() {
    let original = golden();
    let calls = Cell::new(0);
    patch_system_messages(
        &original,
        b"- id: 16\n  en: changed\n",
        MessageLanguage::English,
        &|| {
            calls.set(calls.get() + 1);
            false
        },
    )
    .unwrap();
    for stop in 1..=calls.get() {
        let current = Cell::new(0);
        let result = patch_system_messages(
            &original,
            b"- id: 16\n  en: changed\n",
            MessageLanguage::English,
            &|| {
                current.set(current.get() + 1);
                current.get() == stop
            },
        );
        assert!(matches!(result, Err(MessagePatchError::Cancelled)));
        assert_eq!(original, golden());
    }
}

#[test]
fn encodes_the_icons_and_commands_of_published_mods() {
    let output = patch_system_messages(
        &golden(),
        b"- id: 16\n  je: other letters\n  en: '{:icon item-consumable}{:icon party}{:icon gumi-gear}{:unk08 02 00 06}{:color F0F00080}{:chardelay A1 00}A{:clear }'\n",
        MessageLanguage::English,
        &|| false,
    )
    .unwrap();
    let messages = list::read(&output, MessageLanguage::English, &|| false).unwrap();
    assert_eq!(
        messages[&16],
        vec![
            0x09, 0, 0x09, 19, 0x09, 59, 0x08, 2, 0, 6, 0x07, 0xf0, 0xf0, 0, 0x80, 0x15, 0xa1, 0,
            0x2e, 0x10, 0
        ]
    );

    for text in [
        "{:chardelay A1}",
        "{:unk08 02 00}",
        "{:unk08 02 00 6}",
        "{:unk}",
    ] {
        let patch = format!("- id: 16\n  en: '{text}'\n");
        let language = MessageLanguage::English;
        let result = patch_system_messages(&golden(), patch.as_bytes(), language, &|| false);
        assert!(result.is_err(), "accepted {text}");
    }
}
