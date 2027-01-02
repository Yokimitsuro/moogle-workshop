//! What the player can change in a save.

use std::collections::BTreeSet;
use std::fs;

use super::samples::{DATE, computer, preview, slot};
use crate::bytes::put;
use crate::games::recom::to_playstation_3;
use crate::kind::{Content, Kind, Problem, recognize};
use crate::{Backups, Changes, EditError, FieldView, SaveFile};

fn changes(list: &[(&str, u32)]) -> Changes {
    let list = list.iter();
    list.map(|(id, value)| ((*id).to_owned(), *value)).collect()
}

struct Loose {
    _folder: tempfile::TempDir,
    path: std::path::PathBuf,
    backups: Backups,
}

impl Loose {
    fn new(data: &[u8]) -> Self {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("USR-01");
        fs::write(&path, data).unwrap();
        Self {
            backups: Backups::new(folder.path().join("copies")),
            path,
            _folder: folder,
        }
    }

    fn fields(&self) -> Vec<FieldView> {
        let file = SaveFile::open(&self.path).unwrap();
        let sections = file.sections("USR-01").unwrap();
        sections.into_iter().flat_map(|it| it.fields).collect()
    }

    fn change(&self, list: &[(&str, u32)]) -> crate::error::Result<()> {
        let mut file = SaveFile::open(&self.path)?;
        file.change("USR-01", &changes(list), DATE)?;
        file.save(&self.backups)
    }
}

#[test]
fn no_value_goes_over_its_limits() {
    let kinds = Kind::ALL.into_iter().filter(|kind| *kind != Kind::Melody);
    for kind in kinds {
        let before = slot(kind);
        let file = Loose::new(&before);
        let mut save = SaveFile::open(&file.path).unwrap();
        for field in file.fields() {
            let least = field.choices.first().map_or(field.min, |it| it.value);
            let most = field.choices.last().map_or(field.max, |it| it.value);
            for value in [least.checked_sub(1), Some(most + 1), Some(u32::MAX)] {
                let Some(value) = value else { continue };
                let result = save.change("USR-01", &changes(&[(&field.id, value)]), DATE);
                let is_refused = matches!(result, Err(EditError::Value(_)));
                assert!(is_refused, "{kind:?} {} {value}", field.id);
            }
        }
        save.save(&file.backups).unwrap();
        assert!(fs::read(&file.path).unwrap() == before, "{kind:?}");
    }
}

#[test]
fn a_value_without_a_known_limit_cannot_be_changed() {
    let list = [
        (Kind::Kh1First, "9.hp"),
        (Kind::Kh1First, "9.mp"),
        (Kind::Kh3, "munny"),
        (Kind::Kh3, "experience"),
        (Kind::Kh3Ps4, "munny"),
        (Kind::Com, "experience"),
        (Kind::ComRiku, "experience"),
        (Kind::ReCom, "experience"),
    ];
    for (kind, id) in list {
        let fields = Loose::new(&slot(kind)).fields();
        assert!(fields.iter().all(|field| field.id != id), "{kind:?} {id}");
    }
}

/// The ones of the games, so that nobody makes them wider by mistake.
#[test]
fn the_limits_are_the_ones_of_each_game() {
    let limits = |kind: Kind, id: &str| {
        let fields = Loose::new(&slot(kind)).fields();
        let field = fields.iter().find(|field| field.id == id).unwrap();
        (field.min, field.max)
    };
    let list = [
        (Kind::Kh1, "0.hp", (1, 87)),
        (Kind::Kh1, "9.hp", (1, 90)),
        (Kind::Kh1, "9.mp", (0, 4)),
        (Kind::Kh1First, "0.hp", (1, 84)),
        (Kind::Kh1, "0.strength", (0, 100)),
        (Kind::Kh1, "0.experience", (0, 999_999)),
        (Kind::Kh2, "hp", (20, 120)),
        (Kind::Kh2, "mp", (100, 140)),
        (Kind::Kh2, "drive", (3, 9)),
        (Kind::Kh2First, "drive", (3, 7)),
        (Kind::ReCom, "hp", (80, 560)),
        (Kind::ReCom, "cp", (275, 1625)),
        (Kind::Com, "cp", (275, 1900)),
        (Kind::ComRiku, "attack-points", (10, 30)),
        (Kind::Bbs, "arena-level", (1, 30)),
        (Kind::Kh02, "level", (50, 99)),
    ];
    for (kind, id, expected) in list {
        assert_eq!(limits(kind, id), expected, "{kind:?} {id}");
    }
}

#[test]
fn riku_has_other_numbers_in_re_chain_of_memories() {
    let mut data = slot(Kind::ReCom);
    let ids = |data: &[u8]| -> Vec<_> {
        let fields = Loose::new(data).fields();
        fields.into_iter().map(|field| field.id).collect()
    };
    assert_eq!(ids(&data), ["moogle-points", "level", "hp", "cp"]);
    put(&mut data, 0x2D44, &[0; 4]).unwrap();
    Kind::ReCom.game().seal(&mut data).unwrap();
    assert_eq!(ids(&data), ["level", "hp", "attack-points", "dark-points"]);
    let file = Loose::new(&data);
    file.change(&[("dark-points", 56)]).unwrap();
    assert!(file.change(&[("cp", 300)]).is_err());
    let slots = SaveFile::open(&file.path).unwrap().slots();
    assert_eq!(slots[0].summary.character, Some("Riku"));
}

#[test]
fn every_value_of_every_game_can_be_changed_and_nothing_else_moves() {
    // The one of Melody of Memory has its own tests.
    let kinds = Kind::ALL.into_iter().filter(|kind| *kind != Kind::Melody);
    for kind in kinds {
        let before = slot(kind);
        let file = Loose::new(&before);
        let fields = file.fields();
        let ids: BTreeSet<_> = fields.iter().map(|field| &field.id).collect();
        assert_eq!(ids.len(), fields.len(), "{kind:?}");
        // The largest value, and then the smallest one.
        let most = |field: &FieldView| field.choices.last().map_or(field.max, |it| it.value);
        let least = |field: &FieldView| field.choices.first().map_or(field.min, |it| it.value);
        for value in [most, least] {
            let list: Vec<_> = fields
                .iter()
                .map(|it| (it.id.as_str(), value(it)))
                .collect();
            file.change(&list).unwrap();
            let after = file.fields();
            let now: Vec<_> = after.iter().map(|it| (it.id.as_str(), it.value)).collect();
            assert_eq!(now, list, "{kind:?}");
        }
        let after = fs::read(&file.path).unwrap();
        assert_eq!(recognize(&after), Some(Content::Slot(kind)));
        let moved = before
            .iter()
            .zip(&after)
            .filter(|(one, other)| one != other);
        // Four bytes for each value, and the check.
        assert!(moved.count() <= (fields.len() + 1) * 8, "{kind:?}");
    }
}

/// Calculated with another program, that gives the same as the game for real saves.
#[test]
fn the_check_of_kh2_is_the_one_of_the_game() {
    assert_eq!(slot(Kind::Kh2)[8..12], 0xFD10_D0C6_u32.to_le_bytes());
}

#[test]
fn a_value_that_the_game_cannot_have_is_not_written() {
    let before = slot(Kind::Kh2);
    let file = Loose::new(&before);
    for (id, value) in [
        ("level", 100),
        ("level", 0),
        ("difficulty", 4),
        ("other", 1),
    ] {
        let error = file.change(&[("munny", 5), (id, value)]).unwrap_err();
        assert!(matches!(&error, EditError::Value(other) if other == id));
    }
    assert_eq!(fs::read(&file.path).unwrap(), before);
}

#[test]
fn the_spells_of_kh1_can_be_learned_and_forgotten() {
    let file = Loose::new(&slot(Kind::Kh1));
    let bytes = || {
        let data = fs::read(&file.path).unwrap();
        (data[0x493], data[0x74] >> 1 & 1, data[0xE8] >> 1 & 1)
    };
    file.change(&[("Blizzard.level", 3)]).unwrap();
    assert_eq!(bytes(), (3, 1, 1));
    // The game has the first level for the spells that are not learned.
    file.change(&[("Blizzard.level", 0)]).unwrap();
    assert_eq!(bytes(), (1, 0, 0));
}

#[test]
fn the_list_of_kh1_says_the_same_as_the_save() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("KHFM_WW.png");
    let data = slot(Kind::Kh1);
    let small = preview(&data);
    let name = "BISLPS-25198-07";
    let files: [(&str, &[u8]); 2] = [(name, &data), ("-07/system.bin", &small)];
    fs::write(&path, computer(Kind::Kh1, &files)).unwrap();

    let mut file = SaveFile::open(&path).unwrap();
    let list = changes(&[("0.level", 42), ("munny", 1234), ("difficulty", 2)]);
    file.change(name, &list, DATE + 60).unwrap();
    file.save(&Backups::new(folder.path().join("copies")))
        .unwrap();

    let file = SaveFile::open(&path).unwrap();
    let slot = &file.slots()[0];
    assert_eq!((slot.number, slot.modified), (Some(7), Some(DATE + 60)));
    assert_eq!(slot.summary.level, Some(42));
    assert_eq!(slot.summary.munny, Some(1234));
    assert_eq!(slot.summary.seconds, Some(3600));
    assert_eq!(slot.summary.place.as_deref(), Some("Capilla"));
    let expected = {
        let mut data = preview(&data);
        data[0x08] = 42;
        data[0x0C..0x10].copy_from_slice(&1234_u32.to_le_bytes());
        data[0x38..0x3C].copy_from_slice(&[2, 0, 0, 0]);
        data
    };
    let bytes = fs::read(&path).unwrap();
    assert!(bytes.windows(0x400).step_by(1).any(|part| part == expected));
}

#[test]
fn a_damaged_save_or_another_version_is_only_shown() {
    let broken = |kind, at: usize| {
        let mut data = slot(kind);
        data[at] ^= 1;
        data
    };
    let mut playstation_3 = to_playstation_3(&slot(Kind::ReCom)).unwrap();
    playstation_3[0x3000] ^= 1;
    let mut bbs = slot(Kind::BbsFirst);
    bbs[4] = 0x18;
    let mut ddd = slot(Kind::Ddd);
    ddd[4] = 0x11;
    let cases = [
        (broken(Kind::Kh2, 0x5000), Kind::Kh2, Problem::Damaged),
        (broken(Kind::ReCom, 0x3000), Kind::ReCom, Problem::Damaged),
        (broken(Kind::Bbs, 0x3000), Kind::Bbs, Problem::Damaged),
        (
            broken(Kind::Kh2First, 0x5000),
            Kind::Kh2First,
            Problem::Damaged,
        ),
        (playstation_3, Kind::ReCom, Problem::Damaged),
        (ddd, Kind::Ddd, Problem::OtherVersion),
        (bbs, Kind::Bbs, Problem::OtherVersion),
    ];
    for (data, kind, problem) in cases {
        let file = Loose::new(&data);
        let slots = SaveFile::open(&file.path).unwrap().slots();
        assert_eq!((slots[0].kind, slots[0].problem), (kind, Some(problem)));
        let error = file.change(&[]).unwrap_err();
        assert!(matches!(error, EditError::NotEditable));
    }
}

#[test]
fn other_files_are_not_saves() {
    for data in [
        &b""[..],
        b"KH2",
        b"KH2SJP\x01\0",
        b"BBSS",
        &[5; 0x16C00],
        b"SOMD\x14",
    ] {
        assert_eq!(recognize(data), None);
    }
}
