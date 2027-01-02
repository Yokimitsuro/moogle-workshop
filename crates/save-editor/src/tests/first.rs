//! The games as they were before Final Mix, on PlayStation 2 and PSP.

use std::fs;
use std::path::Path;

use super::place::{Place, replace};
use super::samples::{card, preview_of, psu, slot};
use crate::bytes::{put, put_number};
use crate::kind::{Kind, Problem};
use crate::{EditError, SaveFile, SectionView};

/// A save with some numbers in these places.
fn with(kind: Kind, numbers: &[(usize, usize, u32)]) -> Vec<u8> {
    let mut data = slot(kind);
    for (at, length, number) in numbers {
        put_number(&mut data, *at, *length, *number).unwrap();
    }
    kind.game().seal(&mut data).unwrap();
    data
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
    let mut small = preview_of(Kind::Kh1First, &data);
    put(&mut small, 0x10, &(3600_u32 * 50).to_le_bytes()).unwrap();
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
    put_number(&mut list, 0x38, 4, 0).unwrap();
    assert!(after == psu(name, &[("system.bin", &list), (name, &expected)]));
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
