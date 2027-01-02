//! The two games of Nintendo DS, that keep two copies of each save.

use std::fs;
use std::path::Path;

use super::place::{Place, replace};
use super::samples::slot;
use crate::bytes::put;
use crate::games::ds::{DAYS, Ds, FIRST, RECODED};
use crate::kind::{Kind, Problem};
use crate::{EditError, FieldView, SaveFile, Target};

const GAMES: [(Kind, &Ds); 2] = [(Kind::Days, &DAYS), (Kind::Recoded, &RECODED)];

/// A cartridge with these copies, one after the other. The places that are left have nothing.
fn cartridge(game: &Ds, copies: &[&[u8]]) -> Vec<u8> {
    let mut file = vec![0xFF; 0x1_0000];
    put(&mut file, 0, &game.title.repeat(4)).unwrap();
    for copy in 0..usize::from(game.slots) * 2 {
        let data = copies.get(copy).copied().unwrap_or(&[0; 0x20]);
        put(&mut file, FIRST + copy * game.room, data).unwrap();
    }
    file
}

fn copy_of(file: &[u8], game: &Ds, copy: usize) -> Vec<u8> {
    let start = FIRST + copy * game.room;
    file[start..start + game.length].to_vec()
}

fn field(path: &Path, slot: &str, id: &str) -> FieldView {
    let sections = SaveFile::open(path).unwrap().sections(slot).unwrap();
    let mut fields = sections.into_iter().flat_map(|section| section.fields);
    fields.find(|field| field.id == id).unwrap()
}

fn names(path: &Path) -> Vec<String> {
    let slots = SaveFile::open(path).unwrap().slots();
    slots.into_iter().map(|slot| slot.name).collect()
}

/// A save of Days with these panels owned and set.
fn days(owned: &[(usize, u8)], set: &[u16]) -> Vec<u8> {
    let mut data = vec![0; DAYS.length];
    put(&mut data, 0, &DAYS.mark).unwrap();
    for (number, count) in owned {
        data[0x18 + 0x810 + number] = *count;
    }
    for (index, number) in set.iter().enumerate() {
        put(&mut data, 0x18 + 0xEE0 + index * 2, &number.to_le_bytes()).unwrap();
    }
    Kind::Days.game().seal(&mut data).unwrap();
    data
}

#[test]
fn a_change_goes_to_the_two_copies_of_its_save() {
    for (kind, game) in GAMES {
        let (place, save) = (Place::new(), slot(kind));
        let before = cartridge(game, &[&save, &save, &save, &save]);
        let path = place.file("game.sav", &before);
        let name = format!("{}02", game.name);
        assert_eq!(names(&path), [format!("{}01", game.name), name.clone()]);

        place.change(&path, &name, "munny", 1234).unwrap();
        let after = fs::read(&path).unwrap();
        assert_eq!(field(&path, &name, "munny").value, 1234);
        assert_eq!(after.len(), before.len());
        assert!(game.is_right(&copy_of(&after, game, 2)));
        assert_eq!(copy_of(&after, game, 2), copy_of(&after, game, 3));
        let third = FIRST + 2 * game.room;
        let fifth = FIRST + 4 * game.room;
        assert_eq!(after[..third], before[..third], "the other save");
        assert_eq!(after[fifth..], before[fifth..], "what is after it");
    }
}

#[test]
fn the_second_copy_is_used_when_the_first_one_is_damaged() {
    for (kind, game) in GAMES {
        let (place, save) = (Place::new(), slot(kind));
        let mut damaged = save.clone();
        damaged[0x100] ^= 1;
        let path = place.file("one.sav", &cartridge(game, &[&damaged, &save]));
        let name = format!("{}01", game.name);
        place.change(&path, &name, "munny", 7).unwrap();
        let after = fs::read(&path).unwrap();
        assert_eq!(copy_of(&after, game, 0), copy_of(&after, game, 1));

        let path = place.file("none.sav", &cartridge(game, &[&damaged, &damaged]));
        let slots = SaveFile::open(&path).unwrap().slots();
        assert_eq!(slots[0].problem, Some(Problem::Damaged));
    }
}

#[test]
fn a_save_can_go_to_a_cartridge_that_has_none() {
    for (kind, game) in GAMES {
        let (place, save) = (Place::new(), slot(kind));
        let from = place.file("from.sav", &cartridge(game, &[&save, &save]));
        let to = place.file("to.sav", &cartridge(game, &[]));
        assert!(names(&to).is_empty());
        let first = format!("{}01", game.name);
        let slots = usize::from(game.slots);
        for number in 1..=slots {
            let name = place.copy((&from, &first), &to, &Target::New).unwrap();
            assert_eq!(name, format!("{}{number:02}", game.name));
        }
        let all = vec![&save[..]; slots * 2];
        assert_eq!(fs::read(&to).unwrap(), cartridge(game, &all));
        let more = place.copy((&from, &first), &to, &Target::New);
        assert!(matches!(more, Err(EditError::Full)));
    }
}

#[test]
fn a_save_of_its_own_is_a_whole_cartridge() {
    for (kind, game) in GAMES {
        let (place, save) = (Place::new(), slot(kind));
        let path = place.file("game.sav", &cartridge(game, &[&[], &[], &save, &save]));
        let alone = place.folder.path().join("alone.sav");
        let file = SaveFile::open(&path).unwrap();
        file.export(&format!("{}02", game.name), &alone, &place.backups)
            .unwrap();
        assert_eq!(fs::read(alone).unwrap(), cartridge(game, &[&save, &save]));
    }
}

#[test]
fn the_files_after_the_third_one_of_days_for_pc_open_too() {
    let (place, save) = (Place::new(), slot(Kind::Days));
    let mut copy = save.clone();
    copy.resize(DAYS.room, 0xFF);
    let path = place.file("slots/slot04.sav", &copy.repeat(2));
    place.file("slots/slot12.sav", &copy.repeat(2));
    let folder = path.parent().unwrap();
    let slots = SaveFile::open(folder).unwrap().slots();
    let numbers: Vec<_> = slots.iter().map(|slot| slot.number).collect();
    assert_eq!(numbers, [Some(4), Some(12)]);

    place.change(folder, "slot04.sav", "munny", 99).unwrap();
    let after = fs::read(&path).unwrap();
    assert_eq!(after.len(), 2 * DAYS.room);
    assert_eq!(after[..DAYS.room], after[DAYS.room..]);
    assert!(DAYS.is_right(&after));
    assert_eq!(after[DAYS.length..DAYS.room], copy[DAYS.length..]);

    // From there to a cartridge, and back.
    let cart = place.file("days.sav", &cartridge(&DAYS, &[]));
    let name = place.copy((folder, "slot04.sav"), &cart, &Target::New);
    let name = name.unwrap();
    assert_eq!(field(&cart, &name, "munny").value, 99);
    let to = replace("slot12.sav");
    place.copy((&cart, &name), folder, &to).unwrap();
    assert_eq!(field(folder, "slot12.sav", "munny").value, 99);
}

#[test]
fn the_panels_that_are_set_cannot_be_taken_away() {
    let place = Place::new();
    let save = days(&[(2, 5)], &[2, 0, 2, 3]);
    let path = place.file("days.sav", &cartridge(&DAYS, &[&save, &save]));
    let potion = field(&path, "DAYS-01", "item.002.count");
    assert_eq!((potion.value, potion.min, potion.max), (5, 2, 99));
    let change = |value| place.change(&path, "DAYS-01", "item.002.count", value);
    assert!(matches!(change(1), Err(EditError::Value(_))));
    change(2).unwrap();
}

#[test]
fn a_new_panel_is_one_that_the_player_has_had() {
    let place = Place::new();
    let save = days(&[], &[]);
    let path = place.file("days.sav", &cartridge(&DAYS, &[&save, &save]));
    place.change(&path, "DAYS-01", "item.003.count", 1).unwrap();
    let after = copy_of(&fs::read(&path).unwrap(), &DAYS, 0);
    let changed: Vec<_> = (0x18..after.len())
        .filter(|at| after[*at] != save[*at])
        .map(|at| (at - 0x18, after[at]))
        .collect();
    // The bit 0x4DB + 3, from the highest one of each number of four bytes.
    assert_eq!(changed, [(0xA8, 1 << 1), (0x813, 1)]);
}

#[test]
fn a_folder_shows_the_games_that_it_has() {
    let place = Place::new();
    for (kind, game) in GAMES {
        let save = slot(kind);
        let name = format!("roms/{}.sav", game.slots);
        place.file(&name, &cartridge(game, &[&save, &save]));
    }
    place.file("roms/other.sav", &[0xFF; 0x1_0000]);
    let files = SaveFile::open_all(&place.folder.path().join("roms")).unwrap();
    let games: Vec<_> = files.iter().filter_map(SaveFile::game).collect();
    assert_eq!(games, ["kh-358-2-days", "kh-recoded"]);
}
