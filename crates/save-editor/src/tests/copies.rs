//! Saves that go from one console to another.

use std::fs;
use std::path::Path;

use super::place::{Place, replace};
use super::samples::{DATE, computer, playstation_4, preview, psu, slot};
use crate::games::recom::to_playstation_3;
use crate::kind::Kind;
use crate::{EditError, SaveFile, Target};

/// A save with these munnies.
fn rich(kind: Kind, at: usize, munny: u32) -> Vec<u8> {
    let mut data = slot(kind);
    data[at..at + 4].copy_from_slice(&munny.to_le_bytes());
    kind.game().seal(&mut data).unwrap();
    data
}

const SETTINGS: (&str, &[u8]) = ("BISLPM-66675FM-SYS", b"KH2SJP\x01\0");

#[test]
fn a_save_of_kh2_goes_to_playstation_3_and_back() {
    let place = Place::new();
    let (computer_save, console_save) = (rich(Kind::Kh2, 0x2440, 11), rich(Kind::Kh2, 0x2440, 22));
    let name = "BISLPM-66675FM-00";
    let files = [SETTINGS, (name, &computer_save)];
    let computer = place.file("KHIIFM_WW.png", &computer(Kind::Kh2, &files));
    place.file("PS3/PARAM.SFO", b"settings of the console");
    place.file("PS3/USR-00", &console_save);
    let console = place.folder.path().join("PS3");

    let to = place.copy((&computer, name), &console, &replace("USR-00"));
    assert_eq!(to.unwrap(), "USR-00");
    assert!(fs::read(console.join("USR-00")).unwrap() == computer_save);
    let settings = fs::read(console.join("PARAM.SFO")).unwrap();
    assert_eq!(settings, b"settings of the console");

    fs::write(console.join("USR-00"), &console_save).unwrap();
    let new = place.copy((&console, "USR-00"), &computer, &Target::New);
    assert_eq!(new.unwrap(), "BISLPM-66675FM-01");
    let slots = SaveFile::open(&computer).unwrap().slots();
    let munny: Vec<_> = slots
        .iter()
        .map(|it| (it.number, it.summary.munny))
        .collect();
    assert_eq!(munny, [(Some(1), Some(11)), (Some(2), Some(22))]);
    assert_eq!(slots[1].modified, Some(DATE + 5));

    // A console cannot have new ones, because it has to sign them.
    let error = place.copy((&computer, name), &console, &Target::New);
    assert!(matches!(error, Err(EditError::ReadOnly)));
}

#[test]
fn the_region_of_kh2_is_the_one_of_the_place_where_it_goes() {
    let place = Place::new();
    let mut american = slot(Kind::Kh2);
    american[..8].copy_from_slice(b"KH2U\x2D\0\0\0");
    Kind::Kh2.game().seal(&mut american).unwrap();
    let name = "BASLUS-21005FM-03";
    let card = place.file(
        "save.psu",
        &psu(name, &[("icon.sys", b""), (name, &american)]),
    );
    let computer = place.file("KHIIFM.png", &computer(Kind::Kh2, &[SETTINGS]));
    let new = place.copy((&card, name), &computer, &Target::New).unwrap();
    assert_eq!(new, "BISLPM-66675FM-00");
    let file = SaveFile::open(&computer).unwrap();
    assert_eq!(file.slots()[0].problem, None);
    let bytes = fs::read(&computer).unwrap();
    assert!(bytes.windows(8).any(|part| part == b"KH2J\x3A\0\0\0"));
    place
        .copy((&computer, &new), &card, &replace(name))
        .unwrap();
    let bytes = fs::read(&card).unwrap();
    assert!(bytes.windows(american.len()).any(|part| part == american));
}

#[test]
fn birth_by_sleep_has_another_length_in_each_console() {
    let place = Place::new();
    let (short, mut long) = (rich(Kind::Bbs, 0x59D4, 33), rich(Kind::Bbs, 0x59D4, 44));
    long.resize(0x12000, 0);
    let settings: (&str, &[u8]) = ("XB1-BBS-SYS", b"BBSS");
    let computer = place.file(
        "KHBbSFM_WW.png",
        &computer(Kind::Bbs, &[settings, ("XB1-BBS-01", &long)]),
    );
    let psp = place.file("PSP/SDDATA.BIN", &short);
    let new = place.copy((&psp, "SDDATA.BIN"), &computer, &Target::New);
    assert_eq!(new.unwrap(), "XB1-BBS-02");
    place
        .copy((&computer, "XB1-BBS-01"), &psp, &replace("SDDATA.BIN"))
        .unwrap();
    assert!(fs::read(&psp).unwrap() == long[..short.len()]);
    let munny = |path: &Path| {
        let slots = SaveFile::open(path).unwrap().slots();
        slots.iter().map(|it| it.summary.munny).collect::<Vec<_>>()
    };
    assert_eq!(munny(&psp), [Some(44)]);
    assert_eq!(munny(&computer), [Some(44), Some(33)]);
}

#[test]
fn a_save_of_kh1_takes_its_small_file() {
    let place = Place::new();
    let (one, other) = (rich(Kind::Kh1, 0x1641C, 55), rich(Kind::Kh1, 0x1641C, 66));
    let (small, mut later) = (preview(&one), preview(&other));
    later[0x10..0x14].copy_from_slice(&(7200_u32 * 60).to_le_bytes());
    let name = "BISLPS-25198-01";
    let computer = place.file(
        "KHFM_WW.png",
        &computer(Kind::Kh1, &[(name, &one), ("-01/system.bin", &small)]),
    );
    let card = place.file(
        "save.psu",
        &psu(name, &[("system.bin", &later), (name, &other)]),
    );
    let summary = |path: &Path, name: &str| {
        let slots = SaveFile::open(path).unwrap().slots();
        let slot = slots.into_iter().find(|slot| slot.name == name).unwrap();
        (slot.summary.munny, slot.summary.seconds, slot.summary.place)
    };
    let new = place.copy((&card, name), &computer, &Target::New).unwrap();
    assert_eq!(new, "BISLPS-25198-02");
    let capilla = || Some("Capilla".to_owned());
    assert_eq!(summary(&computer, &new), (Some(66), Some(7200), capilla()));
    assert_eq!(summary(&computer, name), (Some(55), Some(3600), capilla()));

    // Without it, the list says the name of the world.
    let alone = place.file("USR-07", &other);
    place
        .copy((&alone, "USR-07"), &computer, &replace(name))
        .unwrap();
    let world = Some("Traverse Town".to_owned());
    assert_eq!(summary(&computer, name), (Some(66), Some(0), world));
}

#[test]
fn the_list_of_kh1_has_other_letters_on_playstation_2() {
    let place = Place::new();
    let (one, mut other) = (slot(Kind::Kh1), slot(Kind::Kh1));
    other[0x2044] = 7;
    let (small, mut wide) = (preview(&one), preview(&other));
    // `Mar`, with the wide letters, and without the room.
    wide[0x14..0x1B].copy_from_slice(b"\x82\x6C\x82\x81\x82\x92\0");
    wide[0x3E] = 0;
    let name = "BISLPS-25198-01";
    let files: [(&str, &[u8]); 2] = [(name, &one), ("-01/system.bin", &small)];
    let computer = place.file("KHFM_WW.png", &computer(Kind::Kh1, &files));
    let files: [(&str, &[u8]); 2] = [("system.bin", &wide), (name, &other)];
    let card = place.file("save.psu", &psu(name, &files));
    let has = |path: &Path, part: &[u8]| {
        let bytes = fs::read(path).unwrap();
        bytes.windows(part.len()).any(|it| it == part)
    };

    let new = place.copy((&card, name), &computer, &Target::New).unwrap();
    let slots = SaveFile::open(&computer).unwrap().slots();
    let slot = slots.iter().find(|slot| slot.name == new).unwrap();
    assert_eq!(slot.summary.place.as_deref(), Some("Mar"));
    assert!(has(&computer, b"\x37\x45\x56\0"));

    place
        .copy((&computer, name), &card, &replace(name))
        .unwrap();
    wide[0x14..0x24]
        .copy_from_slice(b"\x82\x62\x82\x81\x82\x90\x82\x89\x82\x8C\x82\x8C\x82\x81\0\0");
    assert!(has(&card, &wide[..0x40]));
}

#[test]
fn a_save_only_goes_to_its_own_game() {
    let place = Place::new();
    let kh2 = slot(Kind::Kh2);
    let name = "BISLPM-66675FM-00";
    let computer = place.file(
        "KHIIFM.png",
        &computer(Kind::Kh2, &[SETTINGS, (name, &kh2)]),
    );
    let other = place.file("USR-01", &slot(Kind::ReCom));
    let copy = |target: &Target| place.copy((&other, "USR-01"), &computer, target);
    assert!(matches!(copy(&replace(name)), Err(EditError::OtherGame)));
    assert!(matches!(copy(&Target::New), Err(EditError::SaveFirst)));
    assert!(matches!(copy(&replace("gone")), Err(EditError::NoSlot)));
    let nintendo = place.file("3ds", &slot(Kind::Ddd3ds));
    let save = slot(Kind::Ddd);
    let computer = place.file("PC", &playstation_4(Kind::Ddd, &[("DDD-01", &save)]));
    let error = place.copy((&nintendo, "3ds"), &computer, &replace("DDD-01"));
    assert!(matches!(error, Err(EditError::OtherGame)));
}

#[test]
fn dream_drop_distance_counts_its_saves_from_zero() {
    let place = Place::new();
    let (settings, first) = ("CTR-P-AKH28-SYS", "CTR-P-AKH28-00");
    let save = slot(Kind::Ddd);
    let other = place.file("other", &save);
    let files: [(&str, &[u8]); 2] = [(first, &save), (settings, b"settings")];
    let game = place.file("KH3DHD.png", &computer(Kind::Ddd, &files));
    let name = place.copy((&other, "other"), &game, &Target::New).unwrap();
    assert_eq!(name, "CTR-P-AKH28-01");
    let numbers = SaveFile::open(&game).unwrap().slots().into_iter();
    let numbers: Vec<_> = numbers.map(|save| save.number).collect();
    assert_eq!(numbers, [Some(1), Some(2)]);
}

#[test]
fn a_game_that_never_saved_needs_a_save_first() {
    let place = Place::new();
    let empty = place.file("KHIIFM.png", &computer(Kind::Kh2, &[]));
    let save = place.file("USR-00", &slot(Kind::Kh2));
    let file = SaveFile::open(&empty).unwrap();
    assert!(file.slots().is_empty() && file.new_slot().is_none());
    let error = place.copy((&save, "USR-00"), &empty, &Target::New);
    assert!(matches!(error, Err(EditError::SaveFirst)));
}

#[test]
fn a_game_can_be_full() {
    let place = Place::new();
    let data = slot(Kind::ReCom);
    let names: Vec<_> = (1..=99)
        .map(|it| format!("BISLPM-66676COM-{it:02}"))
        .collect();
    let mut files: Vec<(&str, &[u8])> = names.iter().map(|it| (it.as_str(), &data[..])).collect();
    let full = place.file("full.png", &computer(Kind::ReCom, &files));
    let mut file = SaveFile::open(&full).unwrap();
    assert_eq!(file.new_slot(), None);
    let error = file.copy_inside(&names[0], &Target::New, DATE);
    assert!(matches!(error, Err(EditError::Full)));

    files.remove(4);
    let almost = place.file("almost.png", &computer(Kind::ReCom, &files));
    let mut file = SaveFile::open(&almost).unwrap();
    assert_eq!(file.new_slot(), Some(Kind::ReCom));
    let new = file.copy_inside(&names[0], &Target::New, DATE);
    assert_eq!(new.unwrap(), names[4]);
}

#[test]
fn a_save_can_be_taken_out_alone() {
    let place = Place::new();
    let data = rich(Kind::Kh2, 0x2440, 11);
    let name = "BISLPM-66675FM-00";
    let computer = place.file(
        "KHIIFM.png",
        &computer(Kind::Kh2, &[SETTINGS, (name, &data)]),
    );
    let alone = place.folder.path().join("my save.bin");
    let file = SaveFile::open(&computer).unwrap();
    file.export(name, &alone, &place.backups).unwrap();
    assert!(fs::read(&alone).unwrap() == data);
    let slots = SaveFile::open(&alone).unwrap().slots();
    assert_eq!(slots[0].name, "my save.bin");
    assert_eq!(slots[0].game, "kh2-final-mix");
}

#[test]
fn a_save_taken_out_never_goes_over_the_ones_of_the_game() {
    let place = Place::new();
    let data = slot(Kind::Kh2);
    let name = "BISLPM-66675FM-00";
    let files = [SETTINGS, (name, &data[..])];
    let game = place.file("KHIIFM.png", &computer(Kind::Kh2, &files));
    let console = place.file("PS3/USR-00", &data);
    let console = console.parent().unwrap();
    for (from, name, to) in [
        (&*game, name, game.clone()),
        (console, "USR-00", console.join("USR-00")),
    ] {
        let before = fs::read(&to).unwrap();
        let file = SaveFile::open(from).unwrap();
        let error = file.export(name, &to, &place.backups);
        assert!(matches!(error, Err(EditError::OwnPlace)));
        assert!(fs::read(&to).unwrap() == before);
    }
    // What another file had can come back.
    let other = place.file("other.bin", b"of another program");
    let file = SaveFile::open(&game).unwrap();
    file.export(name, &other, &place.backups).unwrap();
    assert!(fs::read(&other).unwrap() == data);
    place.backups.undo(&other).unwrap();
    assert_eq!(fs::read(&other).unwrap(), b"of another program");
}

#[test]
fn a_save_that_changed_is_not_the_one_that_was_shown() {
    let place = Place::new();
    let console = place.file("USR-00", &slot(Kind::Kh2));
    let shown = SaveFile::open(&console).unwrap().slots().remove(0);
    let check = || SaveFile::open(&console)?.expect("USR-00", &shown.mark);
    check().unwrap();
    place.change(&console, "USR-00", "munny", 9).unwrap();
    assert!(matches!(check(), Err(EditError::Different)));
    place.backups.undo(&console).unwrap();
    check().unwrap();
    let file = SaveFile::open(&console).unwrap();
    let gone = file.expect("USR-01", &shown.mark);
    assert!(matches!(gone, Err(EditError::NoSlot)));
}

#[test]
fn the_time_of_play_is_the_same_on_a_console_with_another_clock() {
    let place = Place::new();
    let time = |path: &Path| {
        let slots = SaveFile::open(path).unwrap().slots();
        slots[0].summary.seconds
    };
    // The televisions of Europe had 50 pictures in a second.
    let mut save = slot(Kind::Kh1First);
    let card = |name: &str, save: &[u8], clock: u32| {
        let mut small = preview(save);
        small[0x10..0x14].copy_from_slice(&(7200 * clock).to_le_bytes());
        let files: [(&str, &[u8]); 2] = [("system.bin", &small), (name, save)];
        place.file(&format!("{name}.psu"), &psu(name, &files))
    };
    let europe = card("BESCES-50971-01", &save, 50);
    save[0x1000] ^= 1;
    let america = card("BASLUS-20370-01", &save, 60);
    assert_eq!((time(&europe), time(&america)), (Some(7200), Some(7200)));
    let target = replace("BASLUS-20370-01");
    let from = (&*europe, "BESCES-50971-01");
    place.copy(from, &america, &target).unwrap();
    assert_eq!(time(&america), Some(7200));

    let kh2 = |region: &[u8; 4], clock: u32| {
        let mut save = slot(Kind::Kh2First);
        save[..4].copy_from_slice(region);
        save[0x1604..0x1608].copy_from_slice(&(7200 * clock).to_le_bytes());
        Kind::Kh2First.game().seal(&mut save).unwrap();
        save
    };
    let europe = place.file("europe", &kh2(b"KH2E", 50));
    let america = place.file("america", &kh2(b"KH2U", 60));
    assert_eq!((time(&europe), time(&america)), (Some(7200), Some(7200)));
    let target = replace("america");
    place.copy((&europe, "europe"), &america, &target).unwrap();
    assert_eq!(time(&america), Some(7200));
}

#[test]
fn a_folder_or_a_file_without_saves_says_so() {
    let place = Place::new();
    let photo = place.file("photos/me.jpg", b"a photo");
    for path in [photo.as_path(), photo.parent().unwrap()] {
        let error = SaveFile::open(path).unwrap_err();
        assert!(matches!(error, EditError::NoSaves(other) if other == path));
    }
}

#[test]
fn re_chain_of_memories_is_written_the_other_way_round_on_playstation_3() {
    const MOOGLE_POINTS: usize = 0x2D58;
    let place = Place::new();
    let console = rich(Kind::ReCom, MOOGLE_POINTS, 0x0102);
    let turned = to_playstation_3(&console).unwrap();
    assert_eq!(turned[..4], [0, 0, 0, 7]);
    assert_eq!(turned[MOOGLE_POINTS..MOOGLE_POINTS + 4], [0, 0, 1, 2]);
    // The names of the decks are text.
    assert_eq!(turned[0x2904..0x2940], console[0x2904..0x2940]);
    place.file("PS3/PARAM.SFO", b"settings of the console");
    let file = place.file("PS3/SYS-01", &turned);
    let folder = place.folder.path().join("PS3");
    let opened = SaveFile::open(&folder).unwrap();
    assert_eq!(opened.slots()[0].problem, None);

    let name = "BISLPM-66676COM-00";
    let own = rich(Kind::ReCom, MOOGLE_POINTS, 0x0304);
    let computer = place.file("KHReCoM.png", &computer(Kind::ReCom, &[(name, &own)]));
    let to = place.copy((&folder, "SYS-01"), &computer, &Target::New);
    let bytes = fs::read(&computer).unwrap();
    assert!(bytes.windows(console.len()).any(|part| part == console));
    assert_ne!(to.unwrap(), name);

    place
        .copy((&computer, name), &folder, &replace("SYS-01"))
        .unwrap();
    assert!(fs::read(&file).unwrap() == to_playstation_3(&own).unwrap());
    place
        .change(&folder, "SYS-01", "moogle-points", 0x0506)
        .unwrap();
    let changed = to_playstation_3(&rich(Kind::ReCom, MOOGLE_POINTS, 0x0506)).unwrap();
    assert!(fs::read(&file).unwrap() == changed);
}
