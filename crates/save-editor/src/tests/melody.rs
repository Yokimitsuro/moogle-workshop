//! Melody of Memory, where a number has the bytes that it needs.

use flate2::Compression;
use flate2::read::DeflateEncoder;
use md5::{Digest as _, Md5};
use moogle_formats_mom_bundle::{Password, encrypt};
use sha2::{Digest as _, Sha256};
use std::fs;
use std::io::Read as _;
use std::path::{Path, PathBuf};

use super::place::{Place, replace};
use crate::kind::{Kind, Problem};
use crate::{Changes, EditError, SaveFile};

const ACCOUNT: &str = "0123456789abcdef";
const NAME: &str = "backup.inf";

fn text(text: &str) -> Vec<u8> {
    [&[0xA0 | text.len() as u8], text.as_bytes()].concat()
}

fn number(number: u32) -> Vec<u8> {
    match u8::try_from(number) {
        Ok(small @ 0..=0x7F) => vec![small],
        _ => [&[0xCE], &number.to_be_bytes()[..]].concat(),
    }
}

fn map(pairs: &[(Vec<u8>, Vec<u8>)]) -> Vec<u8> {
    let mut bytes = vec![0xDE];
    bytes.extend((pairs.len() as u16).to_be_bytes());
    bytes.extend(
        pairs
            .iter()
            .flat_map(|(name, value)| [&name[..], value].concat()),
    );
    bytes
}

fn named(pairs: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let pairs: Vec<_> = pairs
        .iter()
        .map(|(name, value)| (text(name), value.clone()))
        .collect();
    map(&pairs)
}

/// What a save has of a potion, and of the other things like it.
fn item(amount: u32) -> Vec<u8> {
    named(&[
        ("isObtained", vec![if amount > 0 { 0xC3 } else { 0xC2 }]),
        ("possessionNumber", number(amount)),
    ])
}

fn numbered(ids: impl Iterator<Item = u32>, value: impl Fn(u32) -> Vec<u8>) -> Vec<u8> {
    let pairs: Vec<_> = ids.map(|id| (number(id), value(id))).collect();
    map(&pairs)
}

/// A save with this experience in the first team, these potions and this many shards.
fn save(experience: u32, potions: u32, shards: u32) -> Vec<u8> {
    let team = |id| {
        let experience = if id == 120_000_000 { experience } else { 0 };
        named(&[("exp", number(experience)), ("unlocked", vec![0xC3])])
    };
    let usable = |id| item(if id == 80_000_000 { potions } else { 0 });
    let material = |id| item(if id == 230_000_015 { shards } else { 0 });
    let hours = [&[0xCB], &7265.5_f64.to_be_bytes()[..]].concat();
    named(&[
        ("userInfo", named(&[("playTimeDouble", hours)])),
        ("itemMixInfo", named(&[("moogleExp", number(80_000))])),
        (
            "partyInfo",
            named(&[("parties", numbered(120_000_000..120_000_006, team))]),
        ),
        (
            "itemInfo",
            named(&[
                ("msItems", numbered(80_000_000..80_000_005, usable)),
                ("mixItems", numbered(230_000_000..230_000_043, material)),
            ]),
        ),
        ("version", text("1.00")),
    ])
}

fn small(data: &[u8]) -> Vec<u8> {
    let mut small = Vec::new();
    let mut encoder = DeflateEncoder::new(data, Compression::best());
    encoder.read_to_end(&mut small).unwrap();
    small
}

fn closed(account: &str, data: &[u8]) -> Vec<u8> {
    let password = Sha256::digest(format!("aee4b778{account}753e7237"));
    let password = Password::exact(&format!("{password:x}"));
    let bytes = encrypt(small(data), &password);
    [&(bytes.len() as u32).to_le_bytes(), &bytes[..]].concat()
}

/// The four files of an account.
fn computer(place: &Place, account: &str, data: &[u8]) -> PathBuf {
    let bytes = closed(account, data);
    let check = Md5::digest(&bytes[4..]);
    for (end, bytes) in [
        ("", &bytes[..]),
        (".sum", &check),
        (".mrr", &bytes),
        (".mrr.sum", &check),
    ] {
        place.file(&format!("{account}/{NAME}{end}"), bytes);
    }
    place.folder.path().join(account)
}

fn value(path: &Path, id: &str) -> u32 {
    let sections = SaveFile::open(path).unwrap().sections(NAME).unwrap();
    let mut fields = sections.into_iter().flat_map(|section| section.fields);
    fields.find(|field| field.id == id).unwrap().value
}

const LEVEL: &str = "team.120000000.team-level";
const POTIONS: &str = "item.80000000.count";
const SHARDS: &str = "item.230000015.count";

#[test]
fn a_save_of_the_computer_is_read_and_changed() {
    let place = Place::new();
    let folder = computer(&place, ACCOUNT, &save(500, 7, 0));
    let slots = SaveFile::open(&folder).unwrap().slots();
    assert_eq!(slots.len(), 1);
    assert_eq!((slots[0].kind, slots[0].problem), (Kind::Melody, None));
    assert_eq!(slots[0].summary.seconds, Some(7265));
    let values = [LEVEL, POTIONS, SHARDS, "moogle-level"].map(|id| value(&folder, id));
    assert_eq!(values, [3, 7, 0, 2]);

    place.change(&folder, NAME, SHARDS, 300).unwrap();
    // Nothing else changes, and the player has had one.
    let shards = [&[0xCD], &300_u16.to_be_bytes()[..]].concat();
    let expected = save(500, 7, 300);
    let long = number(300);
    let at = expected
        .windows(long.len())
        .position(|part| part == long)
        .unwrap();
    let expected = [&expected[..at], &shards, &expected[at + long.len()..]].concat();
    let bytes = fs::read(folder.join(NAME)).unwrap();
    assert!(bytes == closed(ACCOUNT, &expected));
    assert!(fs::read(folder.join("backup.inf.mrr")).unwrap() == bytes);
    for check in ["backup.inf.sum", "backup.inf.mrr.sum"] {
        assert_eq!(
            fs::read(folder.join(check)).unwrap(),
            Md5::digest(&bytes[4..])[..]
        );
    }

    place.backups.undo(&folder).unwrap();
    let bytes = fs::read(folder.join("backup.inf.mrr")).unwrap();
    assert!(bytes == closed(ACCOUNT, &save(500, 7, 0)));
}

#[test]
fn every_value_can_be_changed() {
    let place = Place::new();
    let path = place.file(NAME, &save(0, 0, 0));
    let fields = || -> Vec<_> {
        let sections = SaveFile::open(&path).unwrap().sections(NAME).unwrap();
        sections.into_iter().flat_map(|it| it.fields).collect()
    };
    let most: Changes = fields().iter().map(|it| (it.id.clone(), it.max)).collect();
    assert_eq!(most.len(), 1 + 4 + 5 + 34);
    let mut file = SaveFile::open(&path).unwrap();
    file.change(NAME, &most, 0).unwrap();
    file.save(&place.backups).unwrap();
    assert!(fields().iter().all(|it| it.value == it.max));
}

#[test]
fn only_a_new_level_changes_the_experience() {
    let place = Place::new();
    let path = place.file(NAME, &save(500, 7, 0));
    place.change(&path, NAME, LEVEL, 3).unwrap();
    assert!(fs::read(&path).unwrap() == save(500, 7, 0));
    place.change(&path, NAME, LEVEL, 99).unwrap();
    assert!(fs::read(&path).unwrap() == save(360_000, 7, 0));
    assert_eq!(value(&path, LEVEL), 99);
    for (id, value) in [(LEVEL, 0), (LEVEL, 100), (POTIONS, 1_000)] {
        let error = place.change(&path, NAME, id, value).unwrap_err();
        assert!(matches!(error, EditError::Value(_)));
    }
}

#[test]
fn a_save_goes_to_another_account_and_to_a_console() {
    let place = Place::new();
    let mine = computer(&place, ACCOUNT, &save(500, 7, 0));
    let other = computer(&place, "fedcba9876543210", &save(0, 1, 1));
    // A console may not lock its saves, or not even make them small.
    let open = place.file("open/backup.inf", &small(&save(0, 2, 2)));
    let plain = place.file("plain/backup.inf", &save(0, 3, 3));
    for to in [&other, &open, &plain] {
        place.copy((&mine, NAME), to, &replace(NAME)).unwrap();
        assert_eq!(value(to, POTIONS), 7);
    }
    let bytes = fs::read(other.join(NAME)).unwrap();
    assert!(bytes == closed("fedcba9876543210", &save(500, 7, 0)));
    assert!(fs::read(&open).unwrap() == small(&save(500, 7, 0)));
    assert!(fs::read(&plain).unwrap() == save(500, 7, 0));
    assert!(!fs::exists(plain.with_extension("inf.sum")).unwrap());

    let alone = place.folder.path().join("alone");
    let file = SaveFile::open(&mine).unwrap();
    file.export(NAME, &alone, &place.backups).unwrap();
    assert!(fs::read(&alone).unwrap() == save(500, 7, 0));
    assert_eq!(file.new_slot(), None);
}

#[test]
fn what_cannot_be_used_is_told() {
    let place = Place::new();
    let of_someone = place.file("nobody/backup.inf", &closed(ACCOUNT, &save(0, 0, 0)));
    let error = SaveFile::open(&of_someone).unwrap_err();
    assert!(matches!(error, EditError::OtherAccount));

    let without_items = named(&[("itemInfo", map(&[])), ("partyInfo", map(&[]))]);
    let other = place.file("other.inf", &without_items);
    let slots = SaveFile::open(&other).unwrap().slots();
    let expected = (Kind::Melody, Some(Problem::OtherVersion));
    assert_eq!((slots[0].kind, slots[0].problem), expected);

    let settings = place.file("settings.inf", &named(&[("volume", number(3))]));
    let error = SaveFile::open(&settings).unwrap_err();
    assert!(matches!(error, EditError::NoSaves(_)));
}
