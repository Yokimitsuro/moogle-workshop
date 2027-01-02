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

#[test]
#[cfg(windows)]
fn a_file_in_use_leaves_everything_as_it_was() {
    use std::os::windows::fs::OpenOptionsExt as _;

    let folder = tempfile::tempdir().unwrap();
    let backups = Backups::new(folder.path().join("copies"));
    let (free, used) = (folder.path().join("free"), folder.path().join("used"));
    let both = |free_text: &str, used_text: &str| {
        let files = [(&free, free_text), (&used, used_text)];
        files.map(|(path, text)| (path.clone(), text.as_bytes().to_vec()))
    };
    for (path, text) in both("one", "one") {
        fs::write(path, text).unwrap();
    }
    backups.replace(folder.path(), &both("two", "two")).unwrap();

    // Other programs can read it, but not change it.
    let reader = fs::OpenOptions::new().read(true).share_mode(1).open(&used);
    assert!(
        backups
            .replace(folder.path(), &both("three", "three"))
            .is_err()
    );
    assert!(backups.undo(folder.path()).is_err());
    assert_eq!(fs::read_to_string(&free).unwrap(), "two");
    drop(reader);
    backups.undo(folder.path()).unwrap();
    assert_eq!(fs::read_to_string(&free).unwrap(), "one");
    assert_eq!(fs::read_to_string(&used).unwrap(), "one");
    assert!(!backups.can_undo(folder.path()));
}

/// Some players keep their saves in another folder, such as one in the cloud, with a link.
#[cfg(unix)]
#[test]
fn a_link_to_a_save_is_still_a_link() {
    let folder = tempfile::tempdir().unwrap();
    let backups = Backups::new(folder.path().join("copies"));
    let (cloud, game) = (folder.path().join("cloud"), folder.path().join("game"));
    fs::create_dir_all(&cloud).unwrap();
    fs::create_dir_all(&game).unwrap();
    let (real, link) = (cloud.join("USR-01"), game.join("USR-01"));
    let original = slot(Kind::Kh2);
    fs::write(&real, &original).unwrap();
    std::os::unix::fs::symlink(&real, &link).unwrap();

    set_munny(&link, "USR-01", 1, &backups);
    assert!(link.is_symlink());
    assert!(fs::read(&real).unwrap() != original);
    backups.undo(&link).unwrap();
    assert!(link.is_symlink());
    assert!(fs::read(&real).unwrap() == original);
}
