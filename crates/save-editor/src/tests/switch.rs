//! The copies of a Nintendo Switch, that have all the games together.

use flate2::{Compression, read::ZlibDecoder, write::ZlibEncoder};
use std::fs;
use std::io::{Cursor, Read as _, Write as _};
use std::path::{Path, PathBuf};
use zip::CompressionMethod::{Deflated, Stored};
use zip::write::{SimpleFileOptions, ZipWriter};

use super::place::{Place, replace};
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
    let count = archive.len();
    let read = |index| {
        let mut file = archive.by_index(index).unwrap();
        let mut data = Vec::new();
        std::io::copy(&mut file, &mut data).unwrap();
        (file.name().to_owned(), data)
    };
    (0..count).map(read).collect()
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

/// A save of KH III as a Nintendo Switch 2 has it.
fn compressed(save: &[u8]) -> Vec<u8> {
    let length = u32::try_from(save.len()).unwrap();
    let mut encoder = ZlibEncoder::new(length.to_le_bytes().to_vec(), Compression::fast());
    encoder.write_all(save).unwrap();
    encoder.finish().unwrap()
}

#[test]
fn a_save_of_kh3_is_compressed_on_a_switch_2() {
    let place = Place::new();
    let (own, mut other) = (slot(Kind::Kh3), slot(Kind::Kh3));
    other[0x2C] = 77;
    other[0x90_0000] ^= 1;
    Kind::Kh3.game().seal(&mut other).unwrap();
    let path = place.file("game/data/slot1.z", &compressed(&own));
    let settings = compressed(b"S@vE\x08\x7B\0\0 and the settings");
    let settings = place.file("game/data/system.z", &settings);
    let folder = place.folder.path().join("game");

    let file = SaveFile::open(&folder).unwrap();
    assert_eq!(file.game(), Some("kh3-remind"));
    let save = file.slots().remove(0);
    assert_eq!((save.name.as_str(), save.number), ("data/slot1.z", Some(1)));
    assert!(matches!(
        SaveFile::open(&settings),
        Err(EditError::NoSaves(_))
    ));

    let from = place.file("slot7.bin", &other);
    let target = replace("data/slot1.z");
    place.copy((&from, "slot7.bin"), &folder, &target).unwrap();
    let bytes = fs::read(&path).unwrap();
    let mut save = Vec::new();
    ZlibDecoder::new(&bytes[4..])
        .read_to_end(&mut save)
        .unwrap();
    assert_eq!(bytes[..4], [0xE8, 0xF4, 0x94, 0]);
    assert!(save == other);

    let sent = place.folder.path().join("sent.bin");
    let file = SaveFile::open(&path).unwrap();
    file.export("slot1.z", &sent, &place.backups).unwrap();
    assert!(fs::read(&sent).unwrap() == other);
    fs::write(&path, &bytes[..bytes.len() - 9]).unwrap();
    assert!(place.change(&path, "slot1.z", "level", 5).is_err());
}

#[test]
fn a_folder_with_all_the_copies_shows_each_game_once() {
    let place = Place::new();
    let com = computer(Kind::ReCom, &[(COM, &slot(Kind::ReCom))]);
    place.file("collection/KHReCoM.png", &com);
    place.file("collection/KHReCoM.png.20261227-234352.bak", &com);
    let save = compressed(&slot(Kind::Kh3));
    place.file("three/data/slot0.z", &save);
    place.file("three/data/slot1.z", &save);
    let found = SaveFile::open_all(place.folder.path()).unwrap();
    let expected = [
        (Some("kh-re-chain-of-memories"), 1),
        (Some("kh3-remind"), 2),
    ];
    assert_eq!(games(&found), expected);
}

/// On PlayStation 4, each save of Birth by Sleep has a folder, and the other games have a file.
#[test]
fn the_saves_of_birth_by_sleep_are_found_next_to_the_other_games() {
    let place = Place::new();
    let (terra, mut aqua) = (slot(Kind::Bbs), slot(Kind::Bbs));
    aqua[0x1B] = 9;
    Kind::Bbs.game().seal(&mut aqua).unwrap();
    let files = [
        (
            "PS4/KH2/SAVE0.DAT",
            computer(Kind::Kh2, &[(KH2, &slot(Kind::Kh2))]),
        ),
        ("PS4/BBS Terra/SAVEDATA.DAT", terra),
        ("PS4/BBS Aqua/SAVEDATA.DAT", aqua),
        (
            "PS4/BBS Aqua/sce_sys/param.sfo",
            b"the name of the save".to_vec(),
        ),
    ];
    let files = files.map(|(name, data)| (name.to_owned(), data));
    for (name, data) in &files {
        place.file(name, data);
    }
    let folder = place.folder.path().join("PS4");
    let zip = place.file("PS4.zip", &zip(&files));
    let expected = [(None, 2), (Some("kh2-final-mix"), 1)];
    for path in [&folder, &zip] {
        let found = SaveFile::open_all(path).unwrap();
        assert_eq!(games(&found), expected, "{}", path.display());
        assert_eq!(found.last().unwrap().path(), path);
    }

    let name = "PS4/BBS Aqua/SAVEDATA.DAT";
    place.change(&zip, name, "level", 50).unwrap();
    place
        .change(&folder, "BBS Aqua/SAVEDATA.DAT", "level", 50)
        .unwrap();
    let changed = fs::read(folder.join("BBS Aqua/SAVEDATA.DAT")).unwrap();
    for ((name, before), (other, after)) in files.iter().zip(unzip(&zip)) {
        assert_eq!(*name, other);
        let is_changed = name.contains("Aqua/SAVEDATA");
        assert!(
            after
                == if is_changed {
                    &changed[..]
                } else {
                    &before[..]
                }
        );
    }
    assert!(place.backups.can_undo(&zip));
}
