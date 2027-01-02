//! The files of the Microsoft Store.

use std::fs;
use std::path::Path;

use super::samples::{DATE, computer, microsoft, preview, slot};
use crate::kind::Kind;
use crate::{Backups, Changes, SaveFile, Target};

const SETTINGS: (&str, &[u8]) = ("BISLPM-66675FM-SYS", b"KH2SJP\x01\0");

#[test]
fn a_game_is_changed_and_goes_to_another_computer() {
    let folder = tempfile::tempdir().unwrap();
    let backups = Backups::new(folder.path().join("copies"));
    let (kh1, kh2) = (slot(Kind::Kh1), slot(Kind::Kh2));
    let small = preview(&kh1);
    let one: [(&str, &[u8]); 2] = [("BISLPS-25198-07", &kh1), ("-07/system.bin", &small)];
    let two: [(&str, &[u8]); 2] = [SETTINGS, ("BISLPM-66675FM-04", &kh2)];
    for (kind, files, new) in [
        (Kind::Kh1, one, "BISLPS-25198-01"),
        (Kind::Kh2, two, "BISLPM-66675FM-00"),
    ] {
        // The store gives them a name that says nothing.
        let path = folder.path().join("0A1B");
        let before = microsoft(kind, &files);
        fs::write(&path, &before).unwrap();
        let mut file = SaveFile::open(&path).unwrap();
        assert_eq!(file.game(), Some(kind.game().id()));
        let name = file.slots()[0].name.clone();
        let changes = Changes::from([("munny".to_owned(), 777)]);
        file.change(&name, &changes, DATE).unwrap();
        assert_eq!(file.copy_inside(&name, &Target::New, DATE).unwrap(), new);
        file.save(&backups).unwrap();
        assert_eq!(fs::read(&path).unwrap().len(), before.len());

        let steam = folder.path().join("steam.png");
        fs::write(&steam, computer(kind, &files)).unwrap();
        let source = SaveFile::open(&path).unwrap();
        assert_eq!(source.slots().len(), 2);
        let mut file = SaveFile::open(&steam).unwrap();
        let target = Target::Replace(name.clone());
        file.copy_from(&source, new, &target, DATE).unwrap();
        file.save(&backups).unwrap();
        let slots = SaveFile::open(&steam).unwrap().slots();
        assert_eq!(slots[0].summary.munny, Some(777));
    }
}

#[test]
fn a_damaged_file_is_not_opened() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("0A1B");
    let mut bytes = microsoft(Kind::Kh2, &[SETTINGS]);
    *bytes.last_mut().unwrap() ^= 1;
    fs::write(&path, bytes).unwrap();
    SaveFile::open(&path).unwrap_err();
}

/// The list of names of a folder, with one that is not there any more.
fn names(files: &[(&str, [u8; 16])]) -> Vec<u8> {
    let mut list = [4_u32, files.len() as u32].map(u32::to_le_bytes).concat();
    for (name, code) in files {
        let letters = name.encode_utf16().flat_map(u16::to_le_bytes);
        let end = list.len() + 128;
        list.extend(letters);
        list.resize(end, 0);
        list.extend([0; 16]);
        list.extend(code);
    }
    list
}

#[test]
fn the_slots_of_kh3_have_the_name_that_the_game_gave_them() {
    let folder = tempfile::tempdir().unwrap();
    let write = |name: &str, bytes: &[u8]| fs::write(folder.path().join(name), bytes).unwrap();
    let code = [
        0x33, 0x22, 0x11, 0x00, 0x55, 0x44, 0x77, 0x66, 0x88, 0x99, 0xAA, 0xBB, 0xCC, 0xDD, 0xEE,
        0xFF,
    ];
    write("00112233445566778899AABBCCDDEEFF", &slot(Kind::Kh3));
    write("container.9", &names(&[("slot1.bin", code)]));
    write(
        "container.12",
        &names(&[("_ph_", [1; 16]), ("slot5.bin", code)]),
    );
    write("container.bak", b"something else");

    let [file] = &SaveFile::open_all(Path::new(folder.path())).unwrap()[..] else {
        panic!("there is only one game");
    };
    let slots = file.slots();
    assert_eq!(slots[0].name, "slot5.bin");
    assert_eq!(slots[0].number, Some(5));
}
