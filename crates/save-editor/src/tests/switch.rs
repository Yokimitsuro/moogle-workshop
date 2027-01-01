//! The copies of a Nintendo Switch, that have all the games together.

use std::fs;
use std::io::{Cursor, Write as _};
use std::path::{Path, PathBuf};
use zip::CompressionMethod::{Deflated, Stored};
use zip::write::{SimpleFileOptions, ZipWriter};

use super::samples::{DATE, computer, slot};
use crate::kind::Kind;
use crate::{Backups, Changes, EditError, SaveFile, Target};

const FOLDER: &str = "KINGDOM HEARTS HD 1.5+2.5 ReMIX";
const KH2: &str = "BISLPM-66675FM-00";
const COM: &str = "BISLPM-66676COM-01";

/// What is in a copy: two games with saves, the settings, and a file of the program that made it.
fn files() -> Vec<(String, Vec<u8>)> {
    let (kh2, com) = (slot(Kind::Kh2), slot(Kind::ReCom));
    let settings = ("BISLPM-66675FM-SYS", &b"KH2SJP\x01\0"[..]);
    let files = [
        ("KHIIFM.png", computer(Kind::Kh2, &[settings, (KH2, &kh2)])),
        ("KHReCoM.png", computer(Kind::ReCom, &[(COM, &com)])),
        ("KH1.5+2.5_system.png", b"\x89PNG\r\n\x1a\n sqEX".to_vec()),
        ("config1525.dat", b"settings".to_vec()),
    ];
    let files = files.map(|(name, data)| (format!("{FOLDER}/{name}"), data));
    let mark = (".nx_save_meta.bin".to_owned(), b"a mark".to_vec());
    files.into_iter().chain([mark]).collect()
}

fn zip(files: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    for (index, (name, data)) in files.iter().enumerate() {
        let method = if index % 2 == 0 { Deflated } else { Stored };
        let options = SimpleFileOptions::default().compression_method(method);
        writer.start_file(name.as_str(), options).unwrap();
        writer.write_all(data).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

fn unzip(path: &Path) -> Vec<(String, Vec<u8>)> {
    let mut archive = zip::ZipArchive::new(fs::File::open(path).unwrap()).unwrap();
    let read = |index| {
        let mut file = archive.by_index(index).unwrap();
        let mut data = Vec::new();
        std::io::copy(&mut file, &mut data).unwrap();
        (file.name().to_owned(), data)
    };
    (0..5).map(read).collect()
}

fn games(files: &[SaveFile]) -> Vec<(Option<&str>, usize)> {
    let mut games: Vec<_> = files
        .iter()
        .map(|file| (file.game(), file.slots().len()))
        .collect();
    games.sort_unstable();
    games
}

const BOTH: [(Option<&str>, usize); 2] = [
    (Some("kh-re-chain-of-memories"), 1),
    (Some("kh2-final-mix"), 1),
];

#[test]
fn a_folder_has_every_game_of_the_console() {
    let temp = tempfile::tempdir().unwrap();
    for (name, data) in files() {
        let path = temp.path().join("backup").join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, data).unwrap();
    }
    let found = SaveFile::open_all(temp.path()).unwrap();
    assert_eq!(games(&found), BOTH);
    let one = SaveFile::open_all(found[0].path()).unwrap();
    assert_eq!((one.len(), one[0].path()), (1, found[0].path()));
}

#[test]
fn a_save_changes_inside_its_zip_and_the_rest_stays() {
    let temp = tempfile::tempdir().unwrap();
    let backups = Backups::new(temp.path().join("copies"));
    let path = temp.path().join("my copy.zip");
    fs::write(&path, zip(&files())).unwrap();
    let before = fs::read(&path).unwrap();

    let found = SaveFile::open_all(&path).unwrap();
    assert_eq!(games(&found), BOTH);
    let inside = path.join(FOLDER).join("KHIIFM.png");
    assert!(found.iter().any(|file| file.path() == inside));

    let mut file = SaveFile::open(&inside).unwrap();
    let changes = Changes::from([("munny".to_owned(), 777)]);
    file.change(KH2, &changes, DATE).unwrap();
    let new = file.copy_inside(KH2, &Target::New, DATE).unwrap();
    file.save(&backups).unwrap();

    let file = SaveFile::open(&inside).unwrap();
    let munny: Vec<_> = file.slots().iter().map(|it| it.summary.munny).collect();
    assert_eq!(
        (munny, new.as_str()),
        (vec![Some(777); 2], "BISLPM-66675FM-01")
    );
    let after = unzip(&path);
    assert_eq!(after.len(), files().len());
    for ((name, data), (other, expected)) in after.iter().zip(files()) {
        assert_eq!(*name, other);
        assert_eq!(*data == expected, !name.ends_with("KHIIFM.png"), "{name}");
    }

    assert!(backups.can_undo(&inside));
    backups.undo(&inside).unwrap();
    assert!(fs::read(&path).unwrap() == before);
}

#[test]
fn a_zip_without_saves_or_that_is_cut_says_so() {
    let temp = tempfile::tempdir().unwrap();
    let write = |name: &str, data: &[u8]| -> PathBuf {
        let path = temp.path().join(name);
        fs::write(&path, data).unwrap();
        path
    };
    let others = write("photos.zip", &zip(&files()[2..]));
    let cut = write("cut.zip", &zip(&files())[..5_000]);
    assert!(matches!(
        SaveFile::open_all(&others),
        Err(EditError::NoSaves(path)) if path == others
    ));
    assert!(matches!(
        SaveFile::open_all(&cut),
        Err(EditError::File { .. })
    ));
    let gone = others.join("KHIIFM.png");
    assert!(matches!(SaveFile::open(&gone), Err(EditError::NoSlot)));
}
