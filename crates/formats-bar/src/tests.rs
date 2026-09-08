use super::*;
use std::cell::Cell;
use std::io::Cursor;

// Hand-authored golden layout: header + two 16-byte records + padding + ABC/DE.
// Expected offsets are literal, not computed by the production writer.
fn golden() -> Vec<u8> {
    let mut bytes = vec![0u8; 82];
    bytes[..8].copy_from_slice(&[0x42, 0x41, 0x52, 1, 2, 0, 0, 0]);
    bytes[16..32].copy_from_slice(&[2, 0, 0, 0, b'i', b't', b'e', b'm', 64, 0, 0, 0, 3, 0, 0, 0]);
    bytes[32..48].copy_from_slice(&[2, 0, 0, 0, b't', b'r', b's', b'r', 80, 0, 0, 0, 2, 0, 0, 0]);
    bytes[64..67].copy_from_slice(b"ABC");
    bytes[80..82].copy_from_slice(b"DE");
    bytes
}

fn read(bytes: Vec<u8>) -> Result<Directory, BarError> {
    let length = bytes.len() as u64;
    read_directory(&mut Cursor::new(bytes), length)
}

#[test]
fn reads_golden_fields_and_exact_selectors() {
    let directory = read(golden()).unwrap();
    assert_eq!(
        directory.entries,
        vec![
            Entry {
                kind: 2,
                name: *b"item",
                offset: 64,
                size: 3
            },
            Entry {
                kind: 2,
                name: *b"trsr",
                offset: 80,
                size: 2
            },
        ]
    );
    assert_eq!(
        directory
            .select(Selector::Named {
                kind: 2,
                name: *b"trsr"
            })
            .unwrap(),
        1
    );
    assert!(
        directory
            .select(Selector::Named {
                kind: 3,
                name: *b"trsr"
            })
            .is_err()
    );
    assert!(directory.select(Selector::Position(2)).is_err());
}

#[test]
fn rejects_every_truncation_of_the_golden_file() {
    let bytes = golden();
    for length in 0..bytes.len() {
        assert!(read(bytes[..length].to_vec()).is_err(), "accepted {length}");
    }
}

#[test]
fn rejects_flags_counts_offsets_sizes_and_overlaps() {
    for (offset, value) in [
        (4, u32::MAX),
        (8, 1),
        (18, 1),
        (24, 32),
        (24, u32::MAX),
        (28, u32::MAX),
        (40, 65),
        (40, 82),
    ] {
        let mut bytes = golden();
        bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
        assert!(read(bytes).is_err(), "offset={offset}, value={value}");
    }
    let mut wrong_magic = golden();
    wrong_magic[3] = 2;
    assert!(read(wrong_magic).is_err());
    assert!(read_directory(&mut Cursor::new(golden()), MAX_CONTAINER + 1).is_err());
}

#[test]
fn named_selection_rejects_ambiguity_while_positions_remain_available() {
    let mut bytes = golden();
    bytes[36..40].copy_from_slice(b"item");
    let directory = read(bytes).unwrap();
    assert!(
        directory
            .select(Selector::Named {
                kind: 2,
                name: *b"item"
            })
            .is_err()
    );
    assert_eq!(directory.select(Selector::Position(1)).unwrap(), 1);
}

#[test]
fn bounded_entry_reads_exact_payload_and_honours_limits_and_cancellation() {
    let data = golden();
    assert_eq!(
        read_entry_bounded(
            &mut Cursor::new(&data),
            data.len() as u64,
            Selector::Named {
                kind: 2,
                name: *b"trsr"
            },
            2,
            &|| false,
        )
        .unwrap(),
        b"DE"
    );
    assert!(matches!(
        read_entry_bounded(
            &mut Cursor::new(&data),
            data.len() as u64,
            Selector::Position(0),
            2,
            &|| false,
        ),
        Err(BarError::Limit)
    ));
    assert!(matches!(
        read_entry_bounded(
            &mut Cursor::new(&data),
            data.len() as u64,
            Selector::Position(0),
            3,
            &|| true,
        ),
        Err(BarError::Cancelled)
    ));
}

#[test]
fn rebuilds_one_payload_and_preserves_the_other_and_original() {
    for selector in [
        Selector::Position(0),
        Selector::Named {
            kind: 2,
            name: *b"item",
        },
    ] {
        let temp = tempfile::tempdir().unwrap();
        let destination = temp.path().join("staged.bar");
        let original = golden();
        let mut input = Cursor::new(original.clone());
        let directory = rebuild_to_new_file(
            &mut input,
            original.len() as u64,
            &destination,
            &[Replacement {
                selector,
                bytes: b"replacement content".to_vec(),
            }],
            &|| false,
        )
        .unwrap();
        assert_eq!(input.into_inner(), original);
        assert_eq!(directory.entries[0].offset, 128);
        assert_eq!(directory.entries[1].offset, 256);
        let bytes = fs::read(destination).unwrap();
        assert_eq!(&bytes[128..147], b"replacement content");
        assert_eq!(&bytes[256..258], b"DE");
        assert_eq!(read(bytes).unwrap(), directory);
    }
}

#[test]
fn cancellation_at_each_callback_keeps_original_and_cleans_output() {
    // Count actual callback boundaries without hard-coding the builder schedule.
    let temp = tempfile::tempdir().unwrap();
    let total = Cell::new(0);
    let data = golden();
    rebuild_to_new_file(
        &mut Cursor::new(&data),
        data.len() as u64,
        &temp.path().join("complete.bar"),
        &[],
        &|| {
            total.set(total.get() + 1);
            false
        },
    )
    .unwrap();
    for boundary in 1..=total.get() {
        let path = temp.path().join(format!("cancel-{boundary}.bar"));
        let calls = Cell::new(0);
        let mut input = Cursor::new(data.clone());
        let result = rebuild_to_new_file(&mut input, data.len() as u64, &path, &[], &|| {
            calls.set(calls.get() + 1);
            calls.get() == boundary
        });
        assert!(
            matches!(result, Err(BarError::Cancelled)),
            "boundary {boundary}"
        );
        assert!(!path.exists());
        assert_eq!(input.into_inner(), data);
    }
}

#[test]
fn preexisting_destination_and_input_file_are_never_overwritten() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("original.bar");
    let data = golden();
    fs::write(&path, &data).unwrap();
    let mut original = File::open(&path).unwrap();
    assert!(rebuild_to_new_file(&mut original, data.len() as u64, &path, &[], &|| false).is_err());
    assert_eq!(fs::read(path).unwrap(), data);
}

#[test]
fn missing_or_duplicate_replacement_selectors_create_no_output() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("invalid.bar");
    for indices in [vec![9], vec![0, 0]] {
        let replacements = indices
            .into_iter()
            .map(|index| Replacement {
                selector: Selector::Position(index),
                bytes: vec![42],
            })
            .collect::<Vec<_>>();
        assert!(
            rebuild_to_new_file(
                &mut Cursor::new(golden()),
                82,
                &path,
                &replacements,
                &|| false
            )
            .is_err()
        );
        assert!(!path.exists());
    }
}

#[test]
fn short_payload_read_cleans_staged_file() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("short.bar");
    // Directory is intact but input has fewer bytes than the caller's bound.
    let mut data = golden();
    data.truncate(65);
    assert!(rebuild_to_new_file(&mut Cursor::new(data), 82, &path, &[], &|| false).is_err());
    assert!(!path.exists());
}

#[test]
fn handles_empty_container_and_zero_sized_replacements() {
    let temp = tempfile::tempdir().unwrap();
    let mut empty = vec![0; 16];
    empty[..4].copy_from_slice(b"BAR\x01");
    let empty_dir = rebuild_to_new_file(
        &mut Cursor::new(empty),
        16,
        &temp.path().join("empty.bar"),
        &[],
        &|| false,
    )
    .unwrap();
    assert!(empty_dir.entries.is_empty());
    let output = temp.path().join("zero.bar");
    let directory = rebuild_to_new_file(
        &mut Cursor::new(golden()),
        82,
        &output,
        &[Replacement {
            selector: Selector::Position(1),
            bytes: vec![],
        }],
        &|| false,
    )
    .unwrap();
    assert_eq!(directory.entries[1].size, 0);
    assert_eq!(read(fs::read(output).unwrap()).unwrap(), directory);
}
