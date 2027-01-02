//! A save that someone sends to another person. What ties a file to its account stays in it, so the
//! game of the other person takes the save as one of its own.

use std::fs;
use std::path::{Path, PathBuf};

use super::place::Place;
use super::samples::{DATE, computer_of, kh3_of, numbered_of, preview, slot};
use crate::kind::Kind;
use crate::{SaveFile, Target};

const ONE: &[u8; 16] = b"the first person";
const OTHER: &[u8; 16] = b"and someone else";

/// A save that is different from the one of `slot`.
fn of_a_friend(kind: Kind) -> Vec<u8> {
    let mut data = slot(kind);
    data[0x2000] ^= 0xFF;
    kind.game().seal(&mut data).unwrap();
    data
}

/// What a person sends: a file that only has the save.
fn send(place: &Place, from: &Path, name: &str) -> PathBuf {
    let sent = place.folder.path().join("sent.bin");
    let file = SaveFile::open(from).unwrap();
    file.export(name, &sent, &place.backups).unwrap();
    sent
}

fn receive(place: &Place, sent: &Path, to: &Path, target: &Target) -> String {
    let source = SaveFile::open(sent).unwrap();
    let name = source.slots().remove(0).name;
    let mut file = SaveFile::open(to).unwrap();
    let name = file.copy_from(&source, &name, target, DATE).unwrap();
    file.save(&place.backups).unwrap();
    name
}

#[test]
fn the_games_with_a_picture_keep_the_mark_of_the_one_who_receives() {
    let games = [
        (Kind::ReCom, "BISLPM-66676COM-"),
        (Kind::Kh2, "BISLPM-66675FM-"),
        (Kind::Bbs, "XB1-BBS-"),
    ];
    for (kind, start) in games {
        let place = Place::new();
        let names = [1, 2].map(|number| format!("{start}{number:02}"));
        let (own, mut save) = (slot(kind), of_a_friend(kind));
        let one = computer_of(ONE, kind, &[(&names[0], &save)]);
        let one = place.file("one.png", &one);
        let before = computer_of(OTHER, kind, &[(&names[0], &own)]);
        let other = place.file("other.png", &before);

        let sent = send(&place, &one, &names[0]);
        let target = Target::New;
        let new = receive(&place, &sent, &other, &target);
        save.resize(kind.game().new_length(), 0);
        let after = computer_of(OTHER, kind, &[(&names[0], &own), (&new, &save)]);
        assert!(fs::read(&other).unwrap() == after, "{kind:?}");
    }
}

#[test]
fn a_save_of_kh1_goes_to_another_person_with_its_small_file() {
    let place = Place::new();
    let (own, save) = (slot(Kind::Kh1), of_a_friend(Kind::Kh1));
    let (small, name) = (preview(&own), "BISLPS-25198-01");
    let file = |person, data: &[u8]| {
        computer_of(
            person,
            Kind::Kh1,
            &[(name, data), ("-01/system.bin", &small)],
        )
    };
    let one = place.file("one.png", &file(ONE, &save));
    let other = place.file("other.png", &file(OTHER, &own));
    let sent = send(&place, &one, name);
    let new = receive(&place, &sent, &other, &Target::New);
    let slots = SaveFile::open(&other).unwrap().slots();
    let places: Vec<_> = slots.iter().map(|it| it.summary.place.as_deref()).collect();
    assert_eq!(places, [Some("Capilla"), Some("Traverse Town")]);
    let back = send(&place, &other, &new);
    assert!(fs::read(back).unwrap() == save);
}

#[test]
fn the_games_that_lock_their_saves_use_the_account_of_the_one_who_receives() {
    let place = Place::new();
    let (own, save) = (slot(Kind::Kh02), of_a_friend(Kind::Kh02));
    let one = place.file("1111/KH0.2BbS_WW.png", &numbered_of("1111", &[(3, &save)]));
    let other = numbered_of("2222", &[(1, &own)]);
    let other = place.file("2222/KH0.2BbS_WW.png", &other);
    let sent = send(&place, &one, "KH0.2-03");
    receive(&place, &sent, &other, &Target::New);
    let after = numbered_of("2222", &[(1, &own), (2, &save)]);
    assert!(fs::read(&other).unwrap() == after);

    let (own, save) = (slot(Kind::Kh3), of_a_friend(Kind::Kh3));
    let one = place.file("1111/KHIII_slot1.bin", &kh3_of("1111", &save));
    let other = place.file("2222/KHIII_slot5.bin", &kh3_of("2222", &own));
    let sent = send(&place, &one, "KHIII_slot1.bin");
    let target = Target::Replace("KHIII_slot5.bin".to_owned());
    receive(&place, &sent, &other, &target);
    assert!(fs::read(&other).unwrap() == kh3_of("2222", &save));
}
