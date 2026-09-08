use super::*;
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
    let reparsed = parse_messages(&output, &|| false).unwrap();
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
    let messages = parse_messages(&output, &|| false).unwrap();
    assert_eq!(
        messages[&16],
        vec![
            0xe5, 0x40, 0xc0, 0x48, 0x07, 0x33, 0x22, 0x11, 0x44, 0x11, 0xfe, 0xff, 0x2c, 0x01, 0
        ]
    );
}

#[test]
fn rejects_truncation_offsets_overlap_and_unterminated_commands() {
    for length in 0..golden().len() {
        assert!(parse_messages(&golden()[..length], &|| false).is_err());
    }
    let mut offset_into_directory = golden();
    offset_into_directory[12..16].copy_from_slice(&8_u32.to_le_bytes());
    assert!(parse_messages(&offset_into_directory, &|| false).is_err());

    let mut overlap = golden();
    overlap[20..24].copy_from_slice(&25_u32.to_le_bytes());
    assert!(matches!(
        parse_messages(&overlap, &|| false),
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
fn rejects_duplicate_unknown_oversized_and_missing_language_patches() {
    for yaml in [
        "- id: 16\n  en: a\n- id: 0x10\n  en: b\n",
        "- id: 16\n  unknown: a\n",
        "- id: -1\n  en: a\n",
        "- id: 16\n  jp: a\n",
        "[]\n",
    ] {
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
    assert!(matches!(
        patch_system_messages(
            &golden(),
            b"- id: 16\n  jp: text\n",
            MessageLanguage::Japanese,
            &|| false
        ),
        Err(MessagePatchError::UnsupportedLanguage)
    ));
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
