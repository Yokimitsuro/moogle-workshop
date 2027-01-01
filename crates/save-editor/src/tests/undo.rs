//! The copies that are made before each change.

use std::fs;
use std::path::Path;

use super::samples::{DATE, slot};
use crate::kind::Kind;
use crate::{Backups, Changes, EditError, SaveFile};

fn set_munny(path: &Path, slot: &str, munny: u32, backups: &Backups) {
    let mut file = SaveFile::open(path).unwrap();
    let changes = Changes::from([("munny".to_owned(), munny)]);
    file.change(slot, &changes, DATE).unwrap();
    file.save(backups).unwrap();
}

#[test]
fn each_change_can_be_undone() {
    let folder = tempfile::tempdir().unwrap();
    let backups = Backups::new(folder.path().join("copies"));
    let save = folder.path().join("console").join("USR-01");
    fs::create_dir_all(save.parent().unwrap()).unwrap();
    let first = slot(Kind::Kh2);
    fs::write(&save, &first).unwrap();
    let console = save.parent().unwrap();

    assert!(!backups.can_undo(console));
    assert!(matches!(
        backups.undo(console),
        Err(EditError::NothingToUndo)
    ));
    set_munny(console, "USR-01", 1, &backups);
    let second = fs::read(&save).unwrap();
    set_munny(console, "USR-01", 2, &backups);
    for before in [second, first] {
        assert!(backups.can_undo(console));
        backups.undo(console).unwrap();
        assert!(fs::read(&save).unwrap() == before);
    }
    assert!(!backups.can_undo(console));
}

#[test]
fn what_was_played_later_is_not_lost() {
    let folder = tempfile::tempdir().unwrap();
    let backups = Backups::new(folder.path().join("copies"));
    let save = folder.path().join("USR-01");
    fs::write(&save, slot(Kind::Kh2)).unwrap();
    set_munny(&save, "USR-01", 1, &backups);
    fs::write(&save, "the game saved again").unwrap();
    assert!(!backups.can_undo(&save));
    assert!(matches!(backups.undo(&save), Err(EditError::ChangedLater)));
    assert_eq!(fs::read(&save).unwrap(), b"the game saved again");
}

#[test]
fn only_the_last_copies_stay() {
    let folder = tempfile::tempdir().unwrap();
    let backups = Backups::new(folder.path().join("copies"));
    let save = folder.path().join("USR-01");
    fs::write(&save, slot(Kind::Kh2)).unwrap();
    for munny in 0..13 {
        set_munny(&save, "USR-01", munny, &backups);
    }
    let copies = fs::read_dir(backups.folder()).unwrap().next().unwrap();
    let files = fs::read_dir(copies.unwrap().path()).unwrap().count();
    assert_eq!(files, 20);
    backups.undo(&save).unwrap();
    let slots = SaveFile::open(&save).unwrap().slots();
    assert_eq!(slots[0].summary.munny, Some(11));
}

#[test]
fn nothing_changes_without_a_copy() {
    let folder = tempfile::tempdir().unwrap();
    // There is a file where the folder of the copies should be.
    let blocked = folder.path().join("copies");
    fs::write(&blocked, "").unwrap();
    let save = folder.path().join("USR-01");
    let before = slot(Kind::Kh2);
    fs::write(&save, &before).unwrap();
    let file = SaveFile::open(&save).unwrap();
    assert!(file.save(&Backups::new(blocked)).is_err());
    assert!(fs::read(&save).unwrap() == before);
}
