use moogle_domain::ProfileId;
use std::fs;
use std::path::{Path, PathBuf};
use tempfile::TempDir;

use crate::{Place, SavesError, Store, Vault, can_have_own_saves};

const KH2: &str = "kh2-final-mix";
const PROGRAM: &str = "KINGDOM HEARTS II FINAL MIX.exe";
const SAVE: &str = "111/KHIIFM_WW.png";

/// A game of Steam with one account, and another game and the settings next to it.
struct Player {
    _temp: TempDir,
    vault: Vault,
    place: Place,
    game: PathBuf,
}

impl Player {
    fn new() -> Self {
        let temp = tempfile::tempdir().unwrap();
        let documents = temp.path().join("Documents");
        let game = documents.join("My Games/KINGDOM HEARTS HD 1.5+2.5 ReMIX/Steam");
        let player = Self {
            vault: Vault::new(temp.path().join("vault")),
            place: Place::of(&documents, KH2, Store::Steam).unwrap(),
            _temp: temp,
            game,
        };
        for name in ["KHFM_WW.png", "KHIIFM_Theater_WW.png", "config1525.dat"] {
            player.write(&format!("111/{name}"), "other");
        }
        player
    }

    fn write(&self, name: &str, text: &str) {
        let path = self.game.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    /// What the game sees.
    fn read(&self, name: &str) -> Option<String> {
        fs::read_to_string(self.game.join(name)).ok()
    }

    fn start(&self, profile: ProfileId) -> String {
        let profile = (profile, "Seed");
        self.vault
            .start(&self.place, profile, Path::new(PROGRAM))
            .unwrap()
    }

    fn own(&self, profile: ProfileId, name: &str) -> Option<String> {
        let folder = self.vault.folder().join("profiles");
        let folder = folder.join(profile.to_string()).join("steam");
        fs::read_to_string(folder.join(name)).ok()
    }

    /// The saves of another game and the settings never change.
    fn assert_rest(&self) {
        for name in ["KHFM_WW.png", "KHIIFM_Theater_WW.png", "config1525.dat"] {
            assert_eq!(self.read(&format!("111/{name}")).unwrap(), "other");
        }
        let names = files_of(&self.game);
        assert!(names.iter().all(|name| !name.contains(".tmp")), "{names:?}");
    }
}

fn files_of(folder: &Path) -> Vec<String> {
    let mut names = Vec::new();
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        if entry.path().is_dir() {
            names.extend(files_of(&entry.path()));
        } else {
            names.push(entry.file_name().into_string().unwrap());
        }
    }
    names
}

#[test]
fn each_profile_has_its_saves_and_the_player_gets_his_own_back() {
    let player = Player::new();
    player.write(SAVE, "mine");
    let date = fs::metadata(player.game.join(SAVE)).unwrap();
    let (first, second) = (ProfileId::new(), ProfileId::new());

    player.start(first);
    assert_eq!(player.read(SAVE), None);
    player.write(SAVE, "first, day 1");
    player.vault.finish(None).unwrap();
    assert_eq!(player.read(SAVE).unwrap(), "mine");
    let back = fs::metadata(player.game.join(SAVE)).unwrap();
    assert_eq!(back.modified().unwrap(), date.modified().unwrap());

    player.start(second);
    assert_eq!(player.read(SAVE), None);
    player.write(SAVE, "second");
    player.vault.finish(None).unwrap();

    player.start(first);
    assert_eq!(player.read(SAVE).unwrap(), "first, day 1");
    player.write(SAVE, "first, day 2");
    player.vault.finish(None).unwrap();

    assert_eq!(player.read(SAVE).unwrap(), "mine");
    assert_eq!(player.own(first, SAVE).unwrap(), "first, day 2");
    let before = player.own(first, "111/KHIIFM_WW.png.old");
    assert_eq!(before.unwrap(), "first, day 1");
    assert_eq!(player.own(second, SAVE).unwrap(), "second");
    assert!(player.vault.playing().unwrap().is_none());
    player.assert_rest();
}

#[test]
fn a_game_without_saves_ends_without_them() {
    let player = Player::new();
    let profile = ProfileId::new();
    player.start(profile);
    // The account appears while it is played.
    player.write("222/KHIIFM_WW.png", "new");
    player.vault.finish(None).unwrap();
    assert_eq!(player.read("222/KHIIFM_WW.png"), None);
    assert_eq!(player.own(profile, "222/KHIIFM_WW.png").unwrap(), "new");
    player.assert_rest();
}

#[test]
fn every_account_is_changed() {
    let player = Player::new();
    player.write(SAVE, "one");
    player.write("222/KHIIFM_WW.png", "two");
    player.start(ProfileId::new());
    assert_eq!(player.read(SAVE), None);
    assert_eq!(player.read("222/KHIIFM_WW.png"), None);
    player.vault.finish(None).unwrap();
    assert_eq!(player.read(SAVE).unwrap(), "one");
    assert_eq!(player.read("222/KHIIFM_WW.png").unwrap(), "two");
}

#[test]
fn what_was_interrupted_is_completed_later() {
    let player = Player::new();
    player.write(SAVE, "mine");
    let profile = ProfileId::new();
    player.start(profile);
    player.write(SAVE, "seed");
    let notes = player.vault.folder().join("playing.json");
    let text = fs::read(&notes).unwrap();
    player.vault.finish(None).unwrap();

    // It stopped after giving the saves back, and before forgetting its notes.
    fs::write(&notes, &text).unwrap();
    player.vault.finish(None).unwrap();
    assert_eq!(player.read(SAVE).unwrap(), "mine");
    assert_eq!(player.own(profile, SAVE).unwrap(), "seed");

    // It stopped after removing the save of the profile.
    fs::write(&notes, &text).unwrap();
    fs::remove_file(player.game.join(SAVE)).unwrap();
    player.vault.finish(None).unwrap();
    assert_eq!(player.read(SAVE).unwrap(), "mine");

    // It stopped before changing anything.
    fs::write(&notes, &text).unwrap();
    player.vault.finish(None).unwrap();
    assert_eq!(player.own(profile, SAVE).unwrap(), "seed");
    assert!(!notes.exists());
    player.assert_rest();
}

#[test]
fn another_session_does_not_end_this_one() {
    let player = Player::new();
    player.write(SAVE, "mine");
    let old = player.start(ProfileId::new());
    player.vault.finish(Some(&old)).unwrap();
    let new = player.start(ProfileId::new());
    player.write(SAVE, "seed");

    player.vault.finish(Some(&old)).unwrap();
    assert_eq!(player.read(SAVE).unwrap(), "seed");
    let playing = player.vault.playing().unwrap().unwrap();
    assert_eq!(
        (playing.session.as_str(), playing.program.to_str().unwrap()),
        (&*new, PROGRAM)
    );
    let again = player.vault.start(
        &player.place,
        (ProfileId::new(), "Other"),
        Path::new(PROGRAM),
    );
    assert!(matches!(again, Err(SavesError::Playing)));
    player.vault.finish(Some(&new)).unwrap();
    assert_eq!(player.read(SAVE).unwrap(), "mine");
}

#[test]
fn nothing_changes_when_the_copy_of_the_player_is_damaged() {
    let player = Player::new();
    player.write(SAVE, "mine");
    player.start(ProfileId::new());
    player.write(SAVE, "seed");
    let copy = player
        .vault
        .folder()
        .join("copies/KINGDOM HEARTS II FINAL MIX/1/steam");
    fs::write(copy.join(SAVE), "broken").unwrap();
    let error = player.vault.finish(None).unwrap_err();
    assert!(matches!(error, SavesError::Damaged(_)), "{error}");
    assert_eq!(player.read(SAVE).unwrap(), "seed");
    assert!(player.vault.playing().unwrap().is_some());
}

#[test]
fn a_change_that_fails_is_undone() {
    let player = Player::new();
    player.write(SAVE, "mine");
    let profile = ProfileId::new();
    player.start(profile);
    player.write("222/KHIIFM_WW.png", "seed");
    player.vault.finish(None).unwrap();
    // The folder of that account is a file now, so its save cannot go there.
    fs::remove_dir_all(player.game.join("222")).unwrap();
    player.write("222", "not a folder");
    let started = player
        .vault
        .start(&player.place, (profile, "Seed"), Path::new(PROGRAM));
    assert!(matches!(started, Err(SavesError::File { .. })));
    assert_eq!(player.read(SAVE).unwrap(), "mine");
    assert!(player.vault.playing().unwrap().is_none());
    assert_eq!(player.own(profile, "222/KHIIFM_WW.png").unwrap(), "seed");
}

#[test]
fn only_the_last_copies_of_the_player_stay() {
    let player = Player::new();
    for day in 1..=8 {
        player.write(SAVE, &format!("day {day}"));
        player.start(ProfileId::new());
        player.vault.finish(None).unwrap();
    }
    let folder = player
        .vault
        .folder()
        .join("copies/KINGDOM HEARTS II FINAL MIX");
    let mut numbers: Vec<_> = crate::files::names(&folder).unwrap();
    numbers.sort();
    assert_eq!(numbers, ["4", "5", "6", "7", "8"]);
    let last = fs::read_to_string(folder.join("8/steam").join(SAVE));
    assert_eq!(last.unwrap(), "day 8");
}

#[test]
fn the_saves_of_a_profile_are_deleted_only_when_asked_and_closed() {
    let player = Player::new();
    let profile = ProfileId::new();
    player.start(profile);
    player.write(SAVE, "seed");
    assert!(matches!(
        player.vault.forget(profile),
        Err(SavesError::Playing)
    ));
    player.vault.finish(None).unwrap();
    player.vault.forget(profile).unwrap();
    assert_eq!(player.own(profile, SAVE), None);
    player.vault.forget(profile).unwrap();
}

#[test]
fn each_store_has_its_folder_and_its_names() {
    let documents = Path::new("Documents");
    let folder = |game, store| Place::of(documents, game, store).unwrap().folder;
    assert_eq!(
        folder("kh1-final-mix", Store::Epic),
        documents.join("KINGDOM HEARTS HD 1.5+2.5 ReMIX/Epic Games Store")
    );
    assert_eq!(
        folder("kh-dream-drop-distance-hd", Store::Steam),
        documents.join("My Games/KINGDOM HEARTS HD 2.8 Final Chapter Prologue/Steam")
    );
    assert!(Place::of(documents, "kh3-remind", Store::Steam).is_none());
    // The saves of this one can be seen, but a profile cannot have its own ones yet.
    assert!(Place::of(documents, "kh-0.2-birth-by-sleep", Store::Steam).is_some());
    assert!(!can_have_own_saves("kh-0.2-birth-by-sleep"));
    assert!(can_have_own_saves(KH2) && !can_have_own_saves("kh-coded"));

    let temp = tempfile::tempdir().unwrap();
    for name in [
        "KHFM.png",
        "KHFM_WW.png",
        "KHFM_JP.png",
        "KHFM_WW.png.old",
        "KHFMs.png",
    ] {
        fs::write(temp.path().join(name), "").unwrap();
    }
    let place = Place::of(documents, "kh1-final-mix", Store::Epic).unwrap();
    let names: Vec<_> = place.saves_in(temp.path()).unwrap().into_keys().collect();
    assert_eq!(names, ["KHFM.png", "KHFM_JP.png", "KHFM_WW.png"]);
}

#[test]
fn the_cloud_is_asked_once_for_each_game() {
    let temp = tempfile::tempdir().unwrap();
    let vault = Vault::new(temp.path().join("vault"));
    assert!(!vault.is_cloud_off("1").unwrap());
    vault.note_cloud_off("1").unwrap();
    vault.note_cloud_off("2").unwrap();
    assert!(vault.is_cloud_off("1").unwrap() && vault.is_cloud_off("2").unwrap());
    assert!(!vault.is_cloud_off("3").unwrap());
}

#[cfg(unix)]
#[test]
fn a_link_is_not_replaced() {
    let player = Player::new();
    player.write("shared.png", "shared");
    std::os::unix::fs::symlink(player.game.join("shared.png"), player.game.join(SAVE)).unwrap();
    let started = player.vault.start(
        &player.place,
        (ProfileId::new(), "Seed"),
        Path::new(PROGRAM),
    );
    assert!(matches!(started, Err(SavesError::Link(_))));
    assert_eq!(player.read(SAVE).unwrap(), "shared");
}
