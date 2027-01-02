//! The files that have several saves inside.

use std::fs;
use std::path::{Path, PathBuf};

use super::samples::{DATE, card, computer, playstation_4, psu, psv, slot};
use crate::archive::Archive;
use crate::kind::Kind;
use crate::lock::Accounts;
use crate::{Backups, Changes, EditError, SaveFile};

const NAME: &str = "BISLPM-66675FM-04";
const SETTINGS: (&str, &[u8]) = ("BISLPM-66675FM-SYS", b"KH2SJP\x01\0 settings");

/// Every kind of file with a save of KH2, and the name that the save has there.
fn all(data: &[u8]) -> Vec<(&'static str, Vec<u8>, String)> {
    let files: [(&str, &[u8]); 3] = [SETTINGS, (NAME, data), ("BISLPM-66675FM-00", data)];
    let inside = format!("{NAME}/{NAME}");
    let on_card: [(&str, &[u8]); 2] = [("other/icon.sys", b"icon"), (&inside, data)];
    let alone: [(&str, &[u8]); 2] = [("icon.sys", b"icon"), (NAME, data)];
    vec![
        ("KHIIFM_WW.png", computer(Kind::Kh2, &files), NAME.into()),
        ("PS4", playstation_4(Kind::Kh2, &files), NAME.into()),
        ("Mcd001.ps2", card(true, &on_card), inside.clone()),
        ("plain.ps2", card(false, &on_card), inside),
        ("save.psu", psu(NAME, &alone), NAME.into()),
        ("save.psv", psv(&alone), NAME.into()),
    ]
}

fn nobody() -> Accounts {
    Accounts::of(Path::new(""))
}

fn write(folder: &Path, name: &str, bytes: &[u8]) -> PathBuf {
    let path = folder.join(name);
    fs::write(&path, bytes).unwrap();
    path
}

#[test]
fn a_file_is_the_same_when_nothing_changes() {
    for (name, bytes, _) in all(&slot(Kind::Kh2)) {
        let archive = Archive::read(bytes.clone(), &nobody()).unwrap();
        let after = archive.finish().unwrap();
        if name == "Mcd001.ps2" {
            // The ones of this test do not have their checks.
            assert_eq!(after.len(), bytes.len());
        } else {
            assert!(after == bytes, "{name}");
        }
    }
}

#[test]
fn a_save_can_be_changed_inside_every_file() {
    let folder = tempfile::tempdir().unwrap();
    let backups = Backups::new(folder.path().join("copies"));
    let before = slot(Kind::Kh2);
    for (name, bytes, slot) in all(&before) {
        let path = write(folder.path(), name, &bytes);
        let mut file = SaveFile::open(&path).unwrap();
        let changes = Changes::from([("munny".to_owned(), 777)]);
        let changed = file.change(&slot, &changes, DATE);
        if name == "save.psv" {
            assert!(matches!(changed, Err(EditError::ReadOnly)));
            assert!(file.is_read_only());
            continue;
        }
        changed.unwrap();
        file.save(&backups).unwrap();
        let file = SaveFile::open(&path).unwrap();
        let slots = file.slots();
        let found = slots.iter().find(|other| other.name == slot).unwrap();
        assert_eq!(found.summary.munny, Some(777), "{name}");
        assert_eq!(found.number, Some(5), "{name}");
        assert_eq!(found.problem, None, "{name}");
        // The other save, the settings and the icons stay.
        let after = fs::read(&path).unwrap();
        let other = before.len() * usize::from(slots.len() > 1);
        assert_eq!(after.len(), bytes.len());
        assert!(
            after
                .windows(other.max(1))
                .any(|part| other == 0 || part == before)
        );
    }
}

#[test]
fn a_picture_keeps_its_account_and_its_check() {
    let data = slot(Kind::Kh2);
    let bytes = computer(Kind::Kh2, &[SETTINGS, (NAME, &data)]);
    let mut archive = Archive::read(bytes.clone(), &nobody()).unwrap();
    archive
        .replace(0, b"KH2SJP\x01\0 others", DATE + 1)
        .unwrap();
    let after = archive.finish().unwrap();
    let list = 8 + 12 + 13 + 8;
    assert_eq!(after[list..list + 16], bytes[list..list + 16]);
    assert_ne!(
        after[list + 16..list + 0x100],
        bytes[list + 16..list + 0x100]
    );
    let end = after.len() - 12 - (12 + 99) - 4;
    let check = crate::bytes::crc32(&[&after[list - 4..end]]);
    assert_eq!(after[end..end + 4], check.to_be_bytes());
}

#[test]
fn the_checks_of_a_memory_card_are_right_after_a_change() {
    let inside = format!("{NAME}/{NAME}");
    let data = vec![0; slot(Kind::Kh2).len()];
    let bytes = card(true, &[(&inside, &data)]);
    let mut archive = Archive::read(bytes.clone(), &nobody()).unwrap();
    // One bit in the sixth byte of the first page.
    archive.replace(0, &[0, 0, 0, 0, 0, 1], DATE).unwrap();
    let after = archive.finish().unwrap();
    let page = after.chunks(528).find(|page| page[5] == 1 && page[0] == 0);
    let empty = [0x77, 0x7F, 0x7F];
    let expected = [[0x77 ^ 0b111, 5, 0x7F ^ 5], empty, empty, empty].concat();
    assert_eq!(page.unwrap()[512..524], expected);
    let moved = bytes.chunks(528).zip(after.chunks(528));
    let moved = moved.filter(|(one, other)| one[..512] != other[..512]);
    assert_eq!(moved.count(), 1);
}

#[test]
fn the_last_file_of_a_psv_can_have_no_length() {
    let data = slot(Kind::Kh2);
    let files: [(&str, &[u8]); 2] = [("icon.sys", b"icon"), (NAME, &data)];
    let mut bytes = psv(&files);
    let length = 0xA0 + 0x3C + 0x10;
    bytes[length..length + 4].fill(0);
    let archive = Archive::read(bytes, &nobody()).unwrap();
    let found = archive.files.iter();
    let found: Vec<_> = found
        .map(|file| (file.name.as_str(), archive.data(file)))
        .collect();
    assert_eq!(found[0], ("icon.sys", b"icon".to_vec()));
    assert!(found[1] == (NAME, data));
}

#[test]
fn a_file_that_is_cut_or_wrong_is_not_used() {
    for (name, bytes, _) in all(&slot(Kind::Kh2)) {
        for length in [0, 7, 40, 300, bytes.len() / 2] {
            let archive = Archive::read(bytes[..length].to_vec(), &nobody());
            assert!(archive.is_err(), "{name} {length}");
        }
    }
    // The table of this card says that the second piece of the save comes after itself.
    let inside = format!("{NAME}/{NAME}");
    let data = slot(Kind::Kh2);
    let mut bytes = card(false, &[(&inside, &data)]);
    let piece = bytes
        .windows(0x400)
        .step_by(0x400)
        .position(|it| it == &data[..0x400]);
    let first = piece.unwrap() - 41;
    let at = 9 * 0x400 + first * 4;
    let next = (first as u32 | 0x8000_0000).to_le_bytes();
    bytes[at..at + 4].copy_from_slice(&next);
    assert!(Archive::read(bytes, &nobody()).unwrap().files.is_empty());
}
