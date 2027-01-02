//! The games as they were before Final Mix, on PlayStation 2 and PSP.

use std::fs;
use std::path::Path;

use super::place::{Place, replace};
use super::samples::{card, computer, psu, slot};
use crate::bytes::{number, put, put_number};
use crate::kind::{Kind, Problem};
use crate::{EditError, SaveFile, SectionView, Target};

/// A save with some numbers in these places.
fn with(kind: Kind, numbers: &[(usize, usize, u32)]) -> Vec<u8> {
    let mut data = slot(kind);
    for (at, length, number) in numbers {
        put_number(&mut data, *at, *length, *number).unwrap();
    }
    kind.game().seal(&mut data).unwrap();
    data
}

const AMERICA: u32 = 20_020_522;
const JAPAN: u32 = 120_020_121;
const SEASIDE: &[u8] = b"\x82\x72\x82\x85\x82\x81\x82\x93\x82\x89\x82\x84\x82\x85";
const TOWN: &[u8] = b"\x82\x73\x82\x92\x82\x81\x82\x96\x82\x85\x82\x92\x82\x93\x82\x85\x81\x40\x82\x73\x82\x8F\x82\x97\x82\x8E";
/// Two letters that only Japan has.
const BEACH: &[u8] = b"\x95\x6C\x95\xD3";

/// The small file of a slot of KH1, with the name of a place.
fn list_of(version: u32, name: &[u8]) -> Vec<u8> {
    let place = if version == JAPAN { 0x14 } else { 0x18 };
    let mut list = vec![0; 0x400];
    put(&mut list, 0, b"KHSQ").unwrap();
    put_number(&mut list, 4, 4, version).unwrap();
    put_number(&mut list, 0x10, 4, 3600 * 50).unwrap();
    put(&mut list, place, name).unwrap();
    // What the game leaves after the name.
    put_number(&mut list, place + 0x24, 4, 0x48_AF00).unwrap();
    list
}

fn sections(path: &Path, name: &str) -> Vec<SectionView> {
    SaveFile::open(path).unwrap().sections(name).unwrap()
}

/// The values of a save, in the order of these names.
fn values(path: &Path, name: &str, ids: &[&str]) -> Vec<u32> {
    let sections = sections(path, name);
    let value = |id: &&str| {
        let mut fields = sections.iter().flat_map(|section| &section.fields);
        fields.find(|field| field.id == **id).unwrap().value
    };
    ids.iter().map(value).collect()
}

fn has_item(path: &Path, name: &str, item: &str) -> bool {
    let sections = sections(path, name);
    let mut fields = sections.iter().flat_map(|section| &section.fields);
    fields.any(|field| field.name == Some(item))
}

#[test]
fn the_first_kh1_opens_from_a_memory_card_and_its_list_changes_too() {
    let place = Place::new();
    let name = "BESCES-50971-01";
    let data = with(Kind::Kh1First, &[(0x1641C, 4, 77), (0x16418, 4, 1)]);
    let small = list_of(AMERICA, SEASIDE);
    let inside = |file: &str| format!("{name}/{file}");
    let path = place.file(
        "Mcd001.ps2",
        &card(
            true,
            &[(&inside("system.bin"), &small), (&inside(name), &data)],
        ),
    );
    let save = SaveFile::open(&path).unwrap().slots().remove(0);
    assert_eq!((save.kind, save.problem), (Kind::Kh1First, None));
    assert_eq!(save.summary.munny, Some(77));
    assert_eq!(save.summary.seconds, Some(3600));

    let path = place.file(
        "save.psu",
        &psu(name, &[("system.bin", &small), (name, &data)]),
    );
    let save = SaveFile::open(&path).unwrap().slots().remove(0);
    assert_eq!((save.number, save.summary.seconds), (Some(1), Some(3600)));
    assert_eq!(values(&path, name, &["munny", "difficulty"]), [77, 1]);
    assert!(has_item(&path, name, "Hi-Potion"));
    assert!(!has_item(&path, name, "Diamond Dust"));

    place.change(&path, name, "difficulty", 0).unwrap();
    let after = fs::read(&path).unwrap();
    let (mut expected, mut list) = (data.clone(), small.clone());
    put_number(&mut expected, 0x16418, 4, 0).unwrap();
    let level = number(&data, 4, 1).unwrap();
    put_number(&mut list, 8, 4, level).unwrap();
    put_number(&mut list, 0xC, 4, 77).unwrap();
    assert!(after == psu(name, &[("system.bin", &list), (name, &expected)]));
}

#[test]
fn the_list_of_the_first_kh1_is_another_one_in_japan() {
    let place = Place::new();
    let data = with(Kind::Kh1First, &[(0x16418, 4, 1)]);
    let save = |name: &str, list: &[u8]| {
        let file = psu(name, &[("system.bin", list), (name, &data)]);
        place.file(&format!("{name}.psu"), &file)
    };
    let (america, japan) = ("BASLUS-20370-01", "BISLPS-25105-01");
    let (own_list, other_list) = (list_of(AMERICA, SEASIDE), list_of(JAPAN, BEACH));
    let (own, other) = (save(america, &own_list), save(japan, &other_list));
    let after = |path: &Path, name: &str, expected: &[u8]| {
        assert!(fs::read(path).unwrap() == psu(name, &[("system.bin", expected), (name, &data)]));
    };
    let level = number(&data, 4, 1).unwrap();
    let munny = number(&data, 0x1641C, 4).unwrap();

    // The letters of Japan are not in the other games, so the list says the world.
    place
        .copy((&other, japan), &own, &replace(america))
        .unwrap();
    let mut expected = list_of(AMERICA, TOWN);
    put_number(&mut expected, 8, 4, level).unwrap();
    put_number(&mut expected, 0xC, 4, munny).unwrap();
    put_number(&mut expected, 0x14, 4, 1).unwrap();
    after(&own, america, &expected);

    let own = save(america, &own_list);
    let slot = SaveFile::open(&own).unwrap().slots().remove(0);
    assert_eq!(slot.summary.place.as_deref(), Some("Seaside"));
    place
        .copy((&own, america), &other, &replace(japan))
        .unwrap();
    let mut expected = list_of(JAPAN, SEASIDE);
    put_number(&mut expected, 8, 4, level).unwrap();
    put_number(&mut expected, 0xC, 4, munny).unwrap();
    after(&other, japan, &expected);
}

#[test]
fn the_first_kh2_keeps_its_things_in_other_places() {
    let places = [
        (Kind::Kh2First, "BESLES-54235-00", 0x22C4, 0x242C),
        (Kind::Kh2Japan, "BISLPM-66233-00", 0x2360, 0x24C8),
    ];
    for (kind, name, forms, drive) in places {
        let place = Place::new();
        let numbers = [
            (0x1600, 4, 1234),
            (0x1658, 1, 2),
            (0x1665, 1, 90),
            (0x166F, 1, 42),
            // The level of Master and of Final Form, that are the third and the fourth one.
            (forms + 2 * 0x28 + 2, 1, 5),
            (forms + 3 * 0x28 + 2, 1, 6),
            (drive + 2, 1, 4),
            (drive + 6, 1, 8),
            // The inventory, what Sora has, and the experience.
            (drive + 0x5C, 1, 33),
            (drive + 0x5C + 0x17, 1, 3),
            (drive + 0x19C, 1, 1 << 6),
            (drive + 0x1BC, 4, 5678),
        ];
        let data = with(kind, &numbers);
        let path = place.file("save.psu", &psu(name, &[("icon.sys", b""), (name, &data)]));
        let save = SaveFile::open(&path).unwrap().slots().remove(0);
        assert_eq!((save.kind, save.problem), (kind, None));
        assert_eq!(save.number, Some(1));
        assert_eq!(save.summary.level, Some(42));
        let ids = [
            "munny",
            "difficulty",
            "hp",
            "Master Form.level",
            "Final Form.level",
            "summons.level",
            "drive",
            "item.000.count",
            "Cure.level",
            "Master Form.owned",
            "Final Form.owned",
            "experience",
        ];
        let expected = [1234, 2, 90, 5, 6, 4, 8, 33, 3, 1, 0, 5678];
        assert_eq!(values(&path, name, &ids), expected, "{kind:?}");
        assert!(!has_item(&path, name, "Limit Form"));
        assert!(!has_item(&path, name, "Centurion"));
        let critical = place.change(&path, name, "difficulty", 3);
        assert!(matches!(critical, Err(EditError::Value(_))));
    }
}

#[test]
fn the_televisions_of_europe_count_the_time_in_another_way() {
    let place = Place::new();
    let mut data = with(Kind::Kh2First, &[(0x1604, 4, 3000)]);
    let seconds = |data: &[u8]| {
        let path = place.file("USR-00", data);
        SaveFile::open(&path).unwrap().slots()[0].summary.seconds
    };
    assert_eq!(seconds(&data), Some(50));
    data[3] = b'E';
    Kind::Kh2First.game().seal(&mut data).unwrap();
    assert_eq!(seconds(&data), Some(60));
}

#[test]
fn the_first_birth_by_sleep_opens_except_the_one_of_japan() {
    let place = Place::new();
    let numbers = [(0x59A8, 4, 999), (0x59AC, 4, 50), (0x59B4, 2, 12)];
    let mut data = with(Kind::BbsFirst, &numbers);
    let path = place.file("PSP/SDDATA.BIN", &data);
    let save = SaveFile::open(&path).unwrap().slots().remove(0);
    assert_eq!((save.kind, save.problem), (Kind::BbsFirst, None));
    assert_eq!(
        (save.summary.level, save.summary.munny),
        (Some(12), Some(50))
    );
    let name = "SDDATA.BIN";
    assert_eq!(values(&path, name, &["experience"]), [999]);

    data[4] = 0x18;
    let path = place.file("Japan/SDDATA.BIN", &data);
    let save = SaveFile::open(&path).unwrap().slots().remove(0);
    assert_eq!(save.problem, Some(Problem::OtherVersion));
}

#[test]
fn a_first_version_only_takes_saves_like_its_own() {
    let pairs = [
        (Kind::Kh1First, Kind::Kh1),
        (Kind::Kh2First, Kind::Kh2),
        (Kind::Kh2First, Kind::Kh2Japan),
        (Kind::BbsFirst, Kind::Bbs),
    ];
    for (one, other) in pairs {
        let place = Place::new();
        let (own, later) = (slot(one), with(one, &[(0x1000, 1, 0xEE)]));
        let path = place.file("USR-01", &own);
        let same = place.file("same", &later);
        let final_mix = place.file("other", &slot(other));
        let error = place.copy((&final_mix, "other"), &path, &replace("USR-01"));
        assert!(matches!(error, Err(EditError::OtherGame)), "{one:?}");
        place
            .copy((&same, "same"), &path, &replace("USR-01"))
            .unwrap();
        assert!(fs::read(&path).unwrap() == later, "{one:?}");
    }
}

#[test]
fn the_decks_of_re_chain_of_memories_have_the_letters_of_their_region() {
    let place = Place::new();
    let decks = |names: [&[u8]; 3]| {
        let mut data = slot(Kind::ReCom);
        put(&mut data, 0x2904, &[0; 60]).unwrap();
        for (index, name) in names.into_iter().enumerate() {
            put(&mut data, 0x2904 + index * 20, name).unwrap();
        }
        Kind::ReCom.game().seal(&mut data).unwrap();
        data
    };
    let name = "BISLPM-66676COM-01";
    let own = decks([b"Baraja 1", b"Baraja 2", b"Baraja 3"]);
    let game = place.file("KHReCoM.png", &computer(Kind::ReCom, &[(name, &own)]));
    // `デッキ 1`, `Ａ` and `デッキ 3`.
    let japan = decks([
        b"\x83\x66\x83\x62\x83\x4C 1",
        b"\x82\x60",
        b"\x83\x66\x83\x62\x83\x4C 3",
    ]);
    let from = place.file("japan", &japan);
    let expected = decks([b"Deck 1", b"A", b"Deck 3"]);
    let new = place.copy((&from, "japan"), &game, &Target::New).unwrap();
    place.copy((&from, "japan"), &game, &replace(name)).unwrap();
    let file = SaveFile::open(&game).unwrap();
    for name in [&new, name] {
        let alone = place.folder.path().join("alone");
        file.export(name, &alone, &place.backups).unwrap();
        assert!(fs::read(&alone).unwrap() == expected, "{name}");
    }
}

#[test]
fn re_chain_of_memories_is_the_same_on_playstation_2() {
    let place = Place::new();
    let name = "BASLUS-21799COM-02";
    let data = with(Kind::ReCom, &[(0x2D58, 4, 321)]);
    let inside = format!("{name}/{name}");
    for (file, bytes) in [
        ("Mcd001.ps2", card(true, &[(&inside, &data)])),
        ("save.psu", psu(name, &[(name, &data)])),
    ] {
        let path = place.file(file, &bytes);
        let save = SaveFile::open(&path).unwrap().slots().remove(0);
        assert_eq!((save.kind, save.number), (Kind::ReCom, Some(2)));
        place.change(&path, &save.name, "moogle-points", 7).unwrap();
        assert_eq!(values(&path, &save.name, &["moogle-points"]), [7]);
    }
}
