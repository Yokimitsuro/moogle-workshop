//! Mods that change the videos of the collections.

use moogle_adapter_pc::{KH1_GAME, KH2_GAME};
use moogle_domain::TransactionId;
use moogle_transaction::InstallerScope;
use std::fs;
use std::path::{Path, PathBuf};

use super::fixture::Fixture;
use crate::play::status::{installed, status};

const OPENING: &str = "STEAM/dt/KH1Movie/OPN.mp4";
const ENDING: &str = "STEAM/dt/KH1Movie/END.mp4";

/// The first Kingdom Hearts with two videos, and a mod for one of them.
fn dubbed() -> Fixture {
    let mut f = Fixture::new();
    write(&f.root, OPENING, b"opening");
    write(&f.root, ENDING, b"ending");
    f.add_file("dub.mod", "KH1Movie/OPN.mp4", "", b"dubbed opening");
    f
}

fn write(root: &Path, path: &str, contents: &[u8]) {
    let path = root.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, contents).unwrap();
}

fn read(f: &Fixture, path: &str) -> Vec<u8> {
    fs::read(f.root.join(path)).unwrap()
}

fn play(f: &Fixture) {
    f.play(Some(f.profile), f.game, &mut || Ok(())).unwrap();
}

fn record(f: &Fixture) -> Option<TransactionId> {
    let videos = installed(&f.root, InstallerScope::Videos).unwrap();
    videos.first().map(|transaction| transaction.id)
}

#[test]
fn a_video_takes_the_place_of_the_one_of_the_game() {
    let f = dubbed();
    play(&f);
    assert_eq!(read(&f, OPENING), b"dubbed opening");
    assert_eq!(read(&f, ENDING), b"ending");
    let transactions = status(&f.root).unwrap().transactions;
    assert_eq!(transactions.len(), 1);
    let files = transactions[0].files.iter();
    let files = files.map(|file| file.replace('\\', "/"));
    assert_eq!(files.collect::<Vec<_>>(), [OPENING]);

    f.play(None, KH1_GAME, &mut || Ok(())).unwrap();
    assert_eq!(read(&f, OPENING), b"opening");
    assert!(status(&f.root).unwrap().transactions.is_empty());
}

#[test]
fn another_mod_changes_and_the_videos_are_not_copied_again() {
    let mut f = dubbed();
    f.add("voice.mod", "remastered/room0.ard/voice.bin", "");
    play(&f);
    assert_eq!(status(&f.root).unwrap().transactions.len(), 2);
    let videos = record(&f);
    assert!(videos.is_some());

    f.enable("voice.mod", false);
    play(&f);
    f.original();
    assert_eq!(read(&f, OPENING), b"dubbed opening");
    assert_eq!(record(&f), videos);

    f.enable("voice.mod", true);
    f.enable("dub.mod", false);
    play(&f);
    assert_eq!(read(&f, OPENING), b"opening");
    assert_eq!(record(&f), None);
    assert_eq!(status(&f.root).unwrap().transactions.len(), 1);
}

#[test]
fn other_videos_take_the_place_of_the_previous_ones() {
    let mut f = dubbed();
    play(&f);
    f.enable("dub.mod", false);
    f.add_file("songs.mod", "STEAM/dt/KH1Movie/END.mp4", "", b"new ending");
    play(&f);
    assert_eq!(read(&f, OPENING), b"opening");
    assert_eq!(read(&f, ENDING), b"new ending");
}

#[test]
fn a_video_that_the_game_already_has_is_not_copied() {
    let f = dubbed();
    write(&f.root, OPENING, b"dubbed opening");
    let date = |f: &Fixture| {
        let file = fs::metadata(f.root.join(OPENING)).unwrap();
        file.modified().unwrap()
    };
    let before = date(&f);
    play(&f);
    assert!(record(&f).is_some());
    play(&f);
    assert_eq!(date(&f), before);
    f.play(None, KH1_GAME, &mut || Ok(())).unwrap();
    assert_eq!(read(&f, OPENING), b"dubbed opening");
}

#[test]
fn a_new_video_goes_next_to_the_others() {
    let mut f = Fixture::new();
    write(&f.root, "EPIC/en/KH1Movie/OPN.mp4", b"opening");
    f.add_file("new.mod", "KH1Movie/EXTRA.mp4", "", b"extra");
    play(&f);
    assert_eq!(read(&f, "EPIC/en/KH1Movie/EXTRA.mp4"), b"extra");
    f.play(None, KH1_GAME, &mut || Ok(())).unwrap();
    assert!(!f.root.join("EPIC/en/KH1Movie/EXTRA.mp4").exists());
}

#[test]
fn a_game_without_videos_stays_as_it_was() {
    let mut f = Fixture::new();
    f.add("voice.mod", "remastered/room0.ard/voice.bin", "");
    play(&f);
    let before = status(&f.root).unwrap().transactions[0].id;
    f.add_file("dub.mod", "KH1Movie/OPN.mp4", "", b"dubbed opening");
    let error = f.play(Some(f.profile), KH1_GAME, &mut || Ok(()));
    assert!(error.unwrap_err().contains("KH1Movie/OPN.mp4"));
    assert_eq!(status(&f.root).unwrap().transactions[0].id, before);
}

#[test]
fn the_store_can_write_a_video_again() {
    let f = dubbed();
    play(&f);
    write(&f.root, OPENING, b"opening");
    play(&f);
    assert_eq!(read(&f, OPENING), b"dubbed opening");

    write(&f.root, OPENING, b"opening of a new version");
    f.play(None, KH1_GAME, &mut || Ok(())).unwrap();
    assert_eq!(read(&f, OPENING), b"opening of a new version");
}

#[test]
fn a_damaged_mod_does_not_take_the_videos_out() {
    let mut f = dubbed();
    play(&f);
    f.add_file("songs.mod", "KH1Movie/END.mp4", "", b"new ending");
    let package = f.temp.path().join("songs.mod.khmod");
    let mut bytes = fs::read(&package).unwrap();
    // The contents go right after the name.
    let name = b"content/file.bin";
    let place = bytes.windows(name.len()).position(|part| part == name);
    bytes[place.unwrap() + name.len() + 2] ^= 0xff;
    fs::write(&package, bytes).unwrap();
    assert!(f.play(Some(f.profile), KH1_GAME, &mut || Ok(())).is_err());
    assert_eq!(read(&f, OPENING), b"dubbed opening");
    assert_eq!(read(&f, ENDING), b"ending");
}

/// Adds the files of a game to the folder of another one of the same collection.
fn join(f: &mut Fixture, other: &Fixture) {
    for folder in ["", "Image/dt"] {
        for entry in fs::read_dir(f.root.join(folder)).unwrap() {
            let file: PathBuf = entry.unwrap().path();
            if file.is_file() {
                let to = other.root.join(folder).join(file.file_name().unwrap());
                fs::copy(&file, to).unwrap();
            }
        }
    }
    f.root = other.root.clone();
}

#[test]
fn the_videos_of_another_game_of_the_collection_stay() {
    let first = dubbed();
    let mut second = Fixture::new_kh2();
    join(&mut second, &first);
    write(
        &first.root,
        "STEAM/juefigs/KH2ReSource/zmovie/en/opn.mp4",
        b"2",
    );
    play(&first);
    second.add("voice.mod", "remastered/room0.ard/voice.bin", "");
    play(&second);
    assert_eq!(read(&first, OPENING), b"dubbed opening");

    second.add_file("dub.mod", "KH2ReSource/zmovie/en/opn.mp4", "", b"dubbed 2");
    play(&second);
    assert_eq!(read(&first, OPENING), b"opening");
    let video = "STEAM/juefigs/KH2ReSource/zmovie/en/opn.mp4";
    assert_eq!(read(&first, video), b"dubbed 2");
    second.play(None, KH2_GAME, &mut || Ok(())).unwrap();
    assert_eq!(read(&first, video), b"2");
}
