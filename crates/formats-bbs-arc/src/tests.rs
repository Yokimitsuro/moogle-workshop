use super::*;
use std::io::Cursor;

fn archive(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"ARC\0");
    bytes.extend_from_slice(&1_u16.to_le_bytes());
    bytes.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    bytes.extend_from_slice(&[0; 8]);
    let mut offset = 16 + entries.len() * 32;
    for (name, payload) in entries {
        bytes.extend_from_slice(&0_u32.to_le_bytes());
        bytes.extend_from_slice(&(offset as u32).to_le_bytes());
        bytes.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        bytes.extend_from_slice(&[0; 4]);
        let mut raw = [0_u8; 16];
        raw[..name.len()].copy_from_slice(name.as_bytes());
        bytes.extend_from_slice(&raw);
        offset = (offset + payload.len() + 15) & !15;
    }
    for (_, payload) in entries {
        bytes.extend_from_slice(payload);
        bytes.resize((bytes.len() + 15) & !15, 0);
    }
    bytes
}

#[test]
fn reads_and_selects_entries() {
    let bytes = archive(&[("first.bin", b"abc"), ("second", b"defg")]);
    let mut input = Cursor::new(&bytes);
    let directory = read_directory(&mut input, bytes.len() as u64).unwrap();
    assert_eq!(directory.entries.len(), 2);
    assert_eq!(directory.entries[0].name, "first.bin");
    assert_eq!(directory.select("second").unwrap(), 1);
    let selected =
        read_entry_bounded(&mut input, bytes.len() as u64, "first.bin", 16, &|| false).unwrap();
    assert_eq!(selected, b"abc");
}

#[test]
fn replaces_and_appends_without_touching_input() {
    let bytes = archive(&[("first.bin", b"abc"), ("second", b"defg")]);
    let original = bytes.clone();
    let temporary = tempfile::tempdir().unwrap();
    let output = temporary.path().join("rebuilt.arc");
    let planned = rebuild_to_new_file(
        &mut Cursor::new(&bytes),
        bytes.len() as u64,
        &output,
        &[
            Replacement {
                name: "first.bin".into(),
                bytes: b"replacement".to_vec(),
            },
            Replacement {
                name: "new.dat".into(),
                bytes: b"new".to_vec(),
            },
        ],
        &|| false,
    )
    .unwrap();
    assert_eq!(planned.entries.len(), 3);
    let rebuilt = std::fs::read(output).unwrap();
    assert_eq!(bytes, original);
    for (name, expected) in [
        ("first.bin", b"replacement".as_slice()),
        ("second", b"defg".as_slice()),
        ("new.dat", b"new".as_slice()),
    ] {
        assert_eq!(
            read_entry_bounded(
                &mut Cursor::new(&rebuilt),
                rebuilt.len() as u64,
                name,
                64,
                &|| false,
            )
            .unwrap(),
            expected
        );
    }
}

#[test]
fn rejects_malformed_ranges_and_duplicate_edits() {
    let mut bytes = archive(&[("first", b"abc")]);
    bytes[20..24].copy_from_slice(&1_u32.to_le_bytes());
    let length = bytes.len() as u64;
    assert!(matches!(
        read_directory(&mut Cursor::new(&bytes), length),
        Err(ArcError::Invalid(_))
    ));

    let clean = archive(&[("first", b"abc")]);
    let temporary = tempfile::tempdir().unwrap();
    assert!(matches!(
        rebuild_to_new_file(
            &mut Cursor::new(&clean),
            clean.len() as u64,
            &temporary.path().join("duplicate.arc"),
            &[
                Replacement {
                    name: "first".into(),
                    bytes: vec![1],
                },
                Replacement {
                    name: "first".into(),
                    bytes: vec![2],
                },
            ],
            &|| false,
        ),
        Err(ArcError::Selector)
    ));
}

#[test]
fn cancellation_removes_partial_output() {
    let bytes = archive(&[("first", &[7; 128 * 1024])]);
    let temporary = tempfile::tempdir().unwrap();
    let output = temporary.path().join("cancelled.arc");
    let calls = std::cell::Cell::new(0);
    let result = rebuild_to_new_file(
        &mut Cursor::new(&bytes),
        bytes.len() as u64,
        &output,
        &[],
        &|| {
            calls.set(calls.get() + 1);
            calls.get() > 3
        },
    );
    assert!(matches!(result, Err(ArcError::Cancelled)));
    assert!(!output.exists());
}

#[test]
fn rejects_link_replacement() {
    let mut bytes = archive(&[("linked", b"")]);
    bytes[16..20].copy_from_slice(&32_u32.to_le_bytes());
    bytes[20..24].copy_from_slice(&0_u32.to_le_bytes());
    let temporary = tempfile::tempdir().unwrap();
    assert!(matches!(
        rebuild_to_new_file(
            &mut Cursor::new(&bytes),
            bytes.len() as u64,
            &temporary.path().join("linked.arc"),
            &[Replacement {
                name: "linked".into(),
                bytes: vec![1],
            }],
            &|| false,
        ),
        Err(ArcError::Selector)
    ));
}
