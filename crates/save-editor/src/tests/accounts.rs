//! 0.2 and KH III, that lock their saves on a computer with the account of the player.

use std::fs;
use std::path::Path;

use super::place::Place;
use super::samples::{DATE, kh3_of, numbered, numbered_of, slot};
use crate::kind::{Kind, Problem};
use crate::{EditError, SaveFile, Target};

const ACCOUNT: &str = "1234";

/// A save of the player, and the one that the game makes by itself.
fn kh02() -> Vec<(usize, Vec<u8>)> {
    let mut data = slot(Kind::Kh02);
    data[0x10..0x14].copy_from_slice(&3725.5_f32.to_le_bytes());
    data[0x20] = 42;
    data[0x24] = 0x15;
    let mut own = data.clone();
    own[0] = 1;
    vec![(0, own), (3, data)]
}

fn borrow(saves: &[(usize, Vec<u8>)]) -> Vec<(usize, &[u8])> {
    let saves = saves.iter();
    saves.map(|(place, data)| (*place, &data[..])).collect()
}

#[test]
fn the_saves_of_kh02_are_read_and_changed_on_every_platform() {
    let place = Place::new();
    let saves = kh02();
    let locked = numbered_of(ACCOUNT, &borrow(&saves));
    let computer = place.file("1234/KH0.2BbS_WW.png", &locked);
    let console = place.file("SDDATA.BIN", &numbered(&borrow(&saves)));
    for (path, length) in [(computer, locked.len()), (console, 0x17_25B0)] {
        let file = SaveFile::open(&path).unwrap();
        assert_eq!(file.game(), Some("kh-0.2-birth-by-sleep"));
        let slots = file.slots();
        let numbers: Vec<_> = slots.iter().map(|slot| slot.number).collect();
        assert_eq!(numbers, [Some(0), Some(3)]);
        let save = &slots[1];
        assert_eq!(save.summary.level, Some(42));
        assert_eq!(save.summary.seconds, Some(3725));
        assert_eq!(save.summary.place.as_deref(), Some("Rocky Path"));
        assert_eq!(save.modified, Some(DATE));

        place.change(&path, &save.name, "level", 99).unwrap();
        let slots = SaveFile::open(&path).unwrap().slots();
        assert_eq!(slots[0].summary.level, Some(42));
        assert_eq!(slots[1].summary.level, Some(99));
        assert_eq!(fs::read(&path).unwrap().len(), length);
    }
}

#[test]
fn a_save_of_kh02_goes_from_a_console_to_a_new_slot_of_the_computer() {
    let place = Place::new();
    let saves = kh02();
    let computer = place.file(
        "1234/KH0.2BbS_WW.png",
        &numbered_of(ACCOUNT, &borrow(&saves)),
    );
    let mut other = saves[0].1.clone();
    other[0x20] = 77;
    let console = place.file("SDDATA.BIN", &numbered(&[(0, &other)]));

    let source = SaveFile::open(&console).unwrap();
    let mut file = SaveFile::open(&computer).unwrap();
    assert_eq!(file.new_slot(), Some(Kind::Kh02));
    let copy = |file: &mut SaveFile, target| file.copy_from(&source, "KH0.2-00", &target, DATE);
    assert_eq!(copy(&mut file, Target::New).unwrap(), "KH0.2-01");
    file.save(&place.backups).unwrap();

    let mut file = SaveFile::open(&computer).unwrap();
    let levels: Vec<_> = file
        .slots()
        .iter()
        .map(|slot| (slot.number, slot.summary.level))
        .collect();
    let expected = [
        (Some(0), Some(42)),
        (Some(1), Some(77)),
        (Some(3), Some(42)),
    ];
    assert_eq!(levels, expected);
    // It is not one of the game itself any more.
    let alone = place.folder.path().join("alone");
    file.export("KH0.2-01", &alone, &place.backups).unwrap();
    assert_eq!(fs::read(&alone).unwrap()[0], 5);
    let first = Target::Replace("KH0.2-00".to_owned());
    copy(&mut file, first).unwrap();
    file.export("KH0.2-00", &alone, &place.backups).unwrap();
    assert_eq!(fs::read(&alone).unwrap()[0], 1);
}

#[test]
fn a_save_of_kh3_keeps_the_lock_of_its_account() {
    let place = Place::new();
    let data = slot(Kind::Kh3);
    let path = place.file("1234/data/KHIII_slot3.bin", &kh3_of(ACCOUNT, &data));
    place.file("1234/data/KHIII_system.bin", &[7; 0x7B29]);
    let folder = path.parent().unwrap();

    let file = SaveFile::open(folder).unwrap();
    assert_eq!(file.game(), Some("kh3-remind"));
    assert_eq!(file.new_slot(), None);
    let [save] = &file.slots()[..] else {
        panic!("there is only one save");
    };
    assert_eq!(save.number, Some(3));
    assert_eq!(save.summary.place.as_deref(), Some("Olympus"));
    assert_eq!(save.modified, Some(DATE));

    place.change(folder, &save.name, "level", 42).unwrap();
    let file = SaveFile::open(folder).unwrap();
    assert_eq!(file.slots()[0].summary.level, Some(42));
    let alone = place.folder.path().join("alone.bin");
    file.export(&save.name, &alone, &place.backups).unwrap();
    let after = fs::read(&alone).unwrap();
    assert_eq!(after[0x2C], 42);

    // The one that was taken out is like the ones of a console, and goes back to the computer.
    let mut file = SaveFile::open(folder).unwrap();
    let target = Target::Replace(save.name.clone());
    let source = SaveFile::open(&alone).unwrap();
    file.copy_from(&source, "alone.bin", &target, DATE).unwrap();
    file.save(&place.backups).unwrap();
    assert!(fs::read(&path).unwrap() == kh3_of(ACCOUNT, &after));
}

#[test]
fn the_saves_of_kh3_of_a_playstation_4_open_next_to_its_photos() {
    let place = Place::new();
    let data = slot(Kind::Kh3Ps4);
    let path = place.file("kh3sv2/data/slot0.bin", &data);
    let other = place.file("kh3sv2/data/slot7.bin", &data);
    place.file("kh3sv2/data/system.bin", b"S@vE\x08\x7B\0\0");
    place.file("kh3sv2/photos/103.jpg", b"\xFF\xD8\xFF\xE0 a photo");
    let folder = place.folder.path().join("kh3sv2");

    let files = SaveFile::open_all(&folder).unwrap();
    let [file] = &files[..] else {
        panic!("there is only one game");
    };
    assert_eq!(file.game(), Some("kh3-remind"));
    let slots = file.slots();
    let numbers: Vec<_> = slots.iter().map(|it| (it.number, it.problem)).collect();
    assert_eq!(numbers, [(Some(0), None), (Some(7), None)]);
    assert_eq!(slots[0].summary.place.as_deref(), Some("Olympus"));

    place.change(&folder, &slots[0].name, "level", 42).unwrap();
    let after = fs::read(&path).unwrap();
    assert_eq!((after[0x2C], after.len()), (42, data.len()));
    let mut file = SaveFile::open(&folder).unwrap();
    let target = Target::Replace(slots[1].name.clone());
    file.copy_inside(&slots[0].name, &target, DATE).unwrap();
    file.save(&place.backups).unwrap();
    assert!(fs::read(&other).unwrap() == after);
}

#[test]
fn a_save_of_kh3_goes_from_a_playstation_4_to_a_computer_and_back() {
    let place = Place::new();
    let (console, mut own) = (slot(Kind::Kh3Ps4), slot(Kind::Kh3));
    own[8..12].copy_from_slice(&[5, 0, 2, 0]);
    own[0xCAB8..0xCAC0].copy_from_slice(b"its name");
    Kind::Kh3.game().seal(&mut own).unwrap();
    let ps4 = place.file("kh3sv2/data/slot0.bin", &console);
    let computer = place.file("1234/KHIII_slot1.bin", &kh3_of(ACCOUNT, &own));
    let copy = |from: &Path, name: &str, to: &Path, place_of: &str| {
        let from = SaveFile::open(from).unwrap();
        let mut file = SaveFile::open(to).unwrap();
        let target = Target::Replace(place_of.to_owned());
        file.copy_from(&from, name, &target, DATE).unwrap();
        file.save(&place.backups).unwrap();
    };

    copy(&ps4, "slot0.bin", &computer, "KHIII_slot1.bin");
    let file = SaveFile::open(&computer).unwrap();
    assert_eq!(file.slots()[0].problem, None);
    let alone = place.folder.path().join("alone.bin");
    file.export("KHIII_slot1.bin", &alone, &place.backups)
        .unwrap();
    let after = fs::read(&alone).unwrap();
    assert_eq!(after.len(), own.len());
    // The version and the names are the ones of the computer. Each part has 8 bytes more.
    assert_eq!(after[..12], own[..12]);
    assert_eq!(after[0x10..0xCAB8], console[0x10..0xCAB8]);
    assert_eq!(after[0xCAB8..0xCAC0], *b"its name");
    assert_eq!(after[0xCAC0..0xCAC8], [0; 8]);
    assert_eq!(after[0xCAC8..0xFDE8], console[0xCAC0..0xFDE0]);
    assert_eq!(after[0xFDE8..0xFDF0], own[0xFDE8..0xFDF0]);
    assert!(after[0x83060..] == console[0x82E80..]);

    place.change(&ps4, "slot0.bin", "level", 7).unwrap();
    copy(&alone, "alone.bin", &ps4, "slot0.bin");
    assert!(fs::read(&ps4).unwrap() == console);
}

#[test]
fn a_save_of_kh3_that_is_damaged_or_old_is_not_touched() {
    let place = Place::new();
    let data = slot(Kind::Kh3);
    let mut locked = kh3_of(ACCOUNT, &data);
    *locked.last_mut().unwrap() ^= 1;
    let mut open = data.clone();
    open[0x50_0000] ^= 1;
    for (name, bytes) in [("1234/one.bin", &locked), ("other.bin", &open)] {
        let path = place.file(name, bytes);
        let name = path.file_name().unwrap().to_str().unwrap();
        let changed = place.change(&path, name, "level", 5);
        assert!(matches!(changed, Err(EditError::NotEditable)));
        assert!(&fs::read(&path).unwrap() == bytes);
    }

    let mut old = data[..data.len() - 0xBF8].to_vec();
    old[4..8].copy_from_slice(&0x94_E8E0_u32.to_le_bytes());
    let path = place.file("1234/old.bin", &kh3_of(ACCOUNT, &old));
    let slots = SaveFile::open(&path).unwrap().slots();
    assert_eq!(slots[0].problem, Some(Problem::OtherVersion));
}

#[test]
fn the_saves_of_someone_else_say_why_they_do_not_open() {
    let place = Place::new();
    let saves = kh02();
    let kh02 = numbered_of(ACCOUNT, &borrow(&saves));
    let paths = [
        place.file("5678/KH0.2BbS_WW.png", &kh02),
        place.file("kh3/slot1.bin", &kh3_of(ACCOUNT, &slot(Kind::Kh3))),
    ];
    for path in paths {
        let error = SaveFile::open(&path).unwrap_err();
        assert!(matches!(error, EditError::OtherAccount));
        let folder = path.parent().unwrap();
        let error = SaveFile::open_all(folder).unwrap_err();
        assert!(matches!(error, EditError::OtherAccount));
    }
}
