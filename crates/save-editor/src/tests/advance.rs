//! Chain of Memories, of Game Boy Advance.

use std::fs;
use std::path::Path;

use super::place::{Place, replace};
use super::samples::slot;
use crate::bytes::put;
use crate::games::com::{RIKU, SORA, check};
use crate::kind::{Kind, Problem};
use crate::{EditError, SaveFile, Target};

const PLACES: [(&str, usize, usize, usize); 4] = [
    ("SORA-01", 0x2F20, SORA.save, 0x30),
    ("SORA-02", 0x4D48, SORA.save, 0x38),
    ("RIKU-01", 0x1EC0, RIKU.save, 0x40),
    ("RIKU-02", 0x26F0, RIKU.save, 0x48),
];

/// A save with what the list says of it at the end.
fn save(kind: Kind, level: u8) -> Vec<u8> {
    let mut data = slot(kind);
    let entry = data.len() - 8;
    data[0x30] = level;
    data[0xBC] = 0xB;
    put(&mut data, 0xB0, &7200_u32.to_le_bytes()).unwrap();
    put(&mut data, entry, &[2, 0xB, level, 1]).unwrap();
    put(&mut data, entry + 4, &7200_u32.to_le_bytes()).unwrap();
    kind.game().seal(&mut data).unwrap();
    data
}

/// A cartridge with these saves, each one twice.
fn cartridge(saves: &[(&str, &[u8])]) -> Vec<u8> {
    let mut file = vec![0xFF; 0x8000];
    file[..0xA0].fill(0);
    put(&mut file, 0x10, b"KHCOM_BACKUP_VER").unwrap();
    for (name, data) in saves {
        let mut places = PLACES.iter();
        let (_, start, length, entry) = places.find(|place| place.0 == *name).unwrap();
        let (save, list) = data.split_at(*length);
        put(&mut file, *start, save).unwrap();
        put(&mut file, start + length, save).unwrap();
        put(&mut file, *entry, list).unwrap();
    }
    let sum = check(&file[..0x50], 0x28);
    put(&mut file, 0x28, &sum.to_le_bytes()).unwrap();
    file.copy_within(0..0x50, 0x50);
    file
}

fn slots(path: &Path) -> Vec<(String, Option<u32>)> {
    let slots = SaveFile::open(path).unwrap().slots();
    let slots = slots.into_iter();
    slots.map(|slot| (slot.name, slot.summary.level)).collect()
}

#[test]
fn the_check_goes_round_at_the_highest_number() {
    assert_eq!(check(&[0xFF, 0xFF, 1, 0], 4), !1);
    assert_eq!(check(&[0xFE, 0xFF, 3, 0], 4), !2);
    // Its own place does not count.
    assert_eq!(check(&[5, 0, 7, 7], 2), !5);
}

#[test]
fn a_change_goes_to_the_list_and_to_the_two_copies() {
    let place = Place::new();
    let (sora, riku) = (save(Kind::Com, 20), save(Kind::ComRiku, 30));
    let before = cartridge(&[("SORA-02", &sora), ("RIKU-01", &riku)]);
    let path = place.file("khcom.sav", &before);
    let file = SaveFile::open(&path).unwrap();
    assert_eq!(file.game(), Some("kh-chain-of-memories"));
    assert_eq!(file.new_slot(), None);
    let all = file.slots();
    let who: Vec<_> = all
        .iter()
        .map(|it| (it.kind, it.summary.character))
        .collect();
    let expected = [(Kind::ComRiku, Some("Riku")), (Kind::Com, Some("Sora"))];
    assert_eq!(who, expected);
    assert_eq!(all[1].number, Some(2));
    assert_eq!(all[1].summary.seconds, Some(7200));
    assert_eq!(all[1].summary.place.as_deref(), Some("Twilight Town"));

    place.change(&path, "SORA-02", "level", 55).unwrap();
    let mut changed = save(Kind::Com, 55);
    changed[0xF14..].copy_from_slice(&[2, 0xB, 55, 1, 0x20, 0x1C, 0, 0]);
    let after = cartridge(&[("SORA-02", &changed), ("RIKU-01", &riku)]);
    assert!(fs::read(&path).unwrap() == after);
}

#[test]
fn a_second_copy_that_is_different_stays_as_it_was() {
    let place = Place::new();
    let sora = save(Kind::Com, 20);
    let mut before = cartridge(&[("SORA-01", &sora)]);
    let second = 0x2F20 + SORA.save;
    before[second + 0x30] = 19;
    let path = place.file("khcom.sav", &before);
    place.change(&path, "SORA-01", "level", 21).unwrap();
    let after = fs::read(&path).unwrap();
    assert_eq!(after[0x2F20 + 0x30], 21);
    assert!(after[second..] == before[second..]);
}

#[test]
fn a_save_goes_to_the_cartridge_of_another_person() {
    let place = Place::new();
    let (own, sent) = (save(Kind::Com, 5), save(Kind::Com, 99));
    let riku = save(Kind::ComRiku, 30);
    let from = place.file("friend.sav", &cartridge(&[("SORA-01", &sent)]));
    let to = place.file(
        "own.sav",
        &cartridge(&[("SORA-02", &own), ("RIKU-01", &riku)]),
    );
    // Nothing of a cartridge can go alone, so what is sent is all of it.
    let alone = place.folder.path().join("sent.sav");
    let file = SaveFile::open(&from).unwrap();
    file.export("SORA-01", &alone, &place.backups).unwrap();
    let copy = |target: &Target| place.copy((&alone, "SORA-01"), &to, target);
    copy(&replace("SORA-02")).unwrap();
    let after = cartridge(&[("SORA-02", &sent), ("RIKU-01", &riku)]);
    assert!(fs::read(&to).unwrap() == after);
    let error = copy(&replace("RIKU-01"));
    assert!(matches!(error, Err(EditError::OtherGame)));
    assert!(copy(&Target::New).is_err());
}

#[test]
fn a_save_of_another_region_takes_the_mark_and_the_letters_of_this_one() {
    let place = Place::new();
    let game = Kind::Com.game();
    let region = |level, version: &[u8], deck: &[u8]| {
        let mut data = save(Kind::Com, level);
        put(&mut data, 0, b"KHCOM_BACKUP_VER000000").unwrap();
        put(&mut data, 0x16, version).unwrap();
        for start in [0xCAE, 0xD8E, 0xE6E] {
            put(&mut data, start, &[0; 20]).unwrap();
            put(&mut data, start, deck).unwrap();
        }
        game.seal(&mut data).unwrap();
        data
    };
    let (europe, america) = (b"Fuego 1", b"D\0e\0c\0k\0 \x001\0");
    let from = place.file(
        "europe.sav",
        &cartridge(&[("SORA-01", &region(70, b"13", europe))]),
    );
    let to = place.file(
        "america.sav",
        &cartridge(&[("SORA-01", &region(5, b"12", america))]),
    );
    place
        .copy((&from, "SORA-01"), &to, &replace("SORA-01"))
        .unwrap();
    let after = cartridge(&[("SORA-01", &region(70, b"12", b"F\0u\0e\0g\0o\0 \x001\0"))]);
    assert!(fs::read(&to).unwrap() == after);
}

#[test]
fn a_cartridge_that_is_damaged_or_empty_is_not_changed() {
    let place = Place::new();
    let sora = save(Kind::Com, 20);
    let mut damaged = cartridge(&[("SORA-01", &sora)]);
    damaged[0x3000] ^= 1;
    let path = place.file("damaged.sav", &damaged);
    let save = SaveFile::open(&path).unwrap().slots().remove(0);
    assert_eq!(save.problem, Some(Problem::Damaged));

    let mut list = cartridge(&[("SORA-01", &sora)]);
    list[0x32] ^= 1;
    for (name, bytes) in [("list.sav", list), ("empty.sav", cartridge(&[]))] {
        let error = SaveFile::open(&place.file(name, &bytes)).unwrap_err();
        assert!(matches!(error, EditError::NoSaves(_)), "{name}");
    }
}

#[test]
fn a_folder_finds_the_cartridge_among_other_games() {
    let place = Place::new();
    let sora = save(Kind::Com, 20);
    place.file("gba/khcom.sav", &cartridge(&[("SORA-01", &sora)]));
    place.file("gba/other.sav", &[0xFF; 0x8000]);
    let files = SaveFile::open_all(&place.folder.path().join("gba")).unwrap();
    assert_eq!(files.len(), 1);
    assert_eq!(slots(files[0].path()), [("SORA-01".to_owned(), Some(20))]);
}
