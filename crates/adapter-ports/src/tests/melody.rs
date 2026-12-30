use moogle_domain::InstallationId;
use moogle_extraction::Extracted;
use moogle_formats_mom_bundle::{Error as KeyError, Password, decrypt, encrypt};
use moogle_product_catalog::{MELODY, MELODY_FILES};
use moogle_transaction::{FileInstaller, InstallControl};
use std::fs;
use std::path::PathBuf;
use tempfile::TempDir;

use super::{plan, program, snapshot, write};
use crate::{Error, LooseFilesAdapter, MelodyFiles, game_at, has_installed_mods, shared_file};

const TITLE: &str = "AssetBundles/scenes/title";
const FONT: &str = "AssetBundles/fonts";
const SONG: &str = "Sead/bgm/song.bytes";

struct Game {
    temp: TempDir,
    root: PathBuf,
}

fn password() -> Password {
    Password::parse("a secret").unwrap()
}

fn unity(text: &str) -> Vec<u8> {
    format!("UnityFS\0{text}").into_bytes()
}

impl Game {
    fn new() -> Self {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("game");
        write(&root, "KINGDOM HEARTS Melody of Memory.exe", &program());
        let files = root.join(MELODY_FILES);
        write(&files, TITLE, &encrypt(unity("title"), &password()));
        write(&files, FONT, &unity("font"));
        write(&files, SONG, b"a song");
        Self { temp, root }
    }

    fn files(&self, password: Option<Password>) -> MelodyFiles {
        MelodyFiles::open(&self.root, password).unwrap()
    }

    fn refuses_another_password(&self) {
        let other = Password::parse("other").unwrap();
        let opened = MelodyFiles::open(&self.root, Some(other)).map(|_| ());
        assert!(matches!(opened, Err(Error::Key(KeyError::WrongKey))));
    }
}

#[test]
fn the_files_are_extracted_without_their_encryption() {
    let game = Game::new();
    let folder = game.temp.path().join("files");
    let extract = |password| game.files(password).extract(&folder, &mut |_| true);
    assert!(matches!(extract(None), Err(Error::NeedsKey)));
    game.refuses_another_password();
    assert!(!folder.exists());

    write(&folder, SONG, b"another song");
    let expected = Extracted {
        files: 3,
        missing: 0,
    };
    assert_eq!(extract(Some(password())).unwrap(), expected);
    let files = snapshot(&folder);
    assert_eq!(files[TITLE], unity("title"));
    assert_eq!(files[FONT], unity("font"));
    assert_eq!(files[SONG], b"another song");
}

#[test]
fn the_files_of_a_mod_are_as_the_game_needs_them() {
    let game = Game::new();
    let files = game.files(Some(password()));
    let changed = files.for_the_game(TITLE, unity("new")).unwrap();
    assert_eq!(decrypt(changed.clone(), &password()).unwrap(), unity("new"));
    // It was already encrypted.
    assert_eq!(files.for_the_game(TITLE, changed.clone()).unwrap(), changed);
    for (path, contents) in [
        (FONT, unity("new")),
        (SONG, b"new".to_vec()),
        ("AssetBundles/new", unity("new")),
    ] {
        let made = files.for_the_game(path, contents.clone());
        assert_eq!(made.unwrap(), contents, "{path}");
    }
    let without = game.files(None).for_the_game(TITLE, unity("new"));
    assert!(matches!(without, Err(Error::NeedsKey)));
}

#[test]
fn the_files_that_did_not_change_are_known() {
    let game = Game::new();
    let files = game.files(Some(password()));
    let file = game.temp.path().join("file");
    let is_same = |path: &str, contents: &[u8]| {
        fs::write(&file, contents).unwrap();
        files.is_same(path, &file).unwrap()
    };
    assert!(is_same(TITLE, &unity("title")));
    assert!(is_same(TITLE, &encrypt(unity("title"), &password())));
    assert!(is_same(SONG, b"a song"));
    assert!(!is_same(TITLE, &unity("other")));
    assert!(!is_same("Sead/new.bytes", b"a song"));
    assert_eq!(files.find(TITLE).as_deref(), Some(TITLE));
    assert_eq!(files.find("AssetBundles/scenes"), None);
    assert_eq!(files.find("AssetBundles/other"), None);
}

#[test]
fn a_mod_is_installed_and_taken_out() {
    let game = Game::new();
    let id = InstallationId::new();
    let stage = game.temp.path().join("stage");
    fs::create_dir(&stage).unwrap();
    let before = snapshot(&game.root);
    assert_eq!(game_at(&game.root), Some(MELODY));
    let target = format!("{MELODY_FILES}/{TITLE}");
    let (plan, content) = plan(id, &[("mod.one", &target, b"mod")]);
    let adapter = LooseFilesAdapter::open(MELODY, &game.root, id, &mut |_| true).unwrap();
    let prepared = adapter.prepare(&plan, &content, &stage, &mut |_| true);
    let prepared = prepared.unwrap();
    prepared.install(&mut |_| InstallControl::Continue).unwrap();
    assert_eq!(fs::read(game.root.join(&target)).unwrap(), b"mod");
    assert!(has_installed_mods(&game.root).unwrap());

    let mut installer = FileInstaller::open(&game.root, id).unwrap();
    installer.set_shared_files(shared_file);
    for journal in installer.transactions().unwrap() {
        let continues = &mut |_| InstallControl::Continue;
        installer.rollback(journal.id, continues).unwrap();
    }
    installer.prune_rolled_back().unwrap();
    drop(installer);
    assert!(!has_installed_mods(&game.root).unwrap());
    let mut after = snapshot(&game.root);
    after.retain(|name, _| !name.starts_with(".moogle"));
    assert_eq!(after, before);
}
