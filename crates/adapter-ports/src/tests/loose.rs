use moogle_domain::InstallationId;
use moogle_transaction::{FileInstaller, InstallControl};
use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;
use tempfile::TempDir;

use super::{File, plan, program, read, snapshot, write};
use crate::{
    Error, LooseFilesAdapter, PreparedFiles, game_at, is_managed_install_path, shared_file,
};

struct Game {
    _temp: TempDir,
    stage: PathBuf,
    root: PathBuf,
    id: InstallationId,
}

impl Game {
    fn new() -> Self {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("game");
        write(&root, "KH coded.exe", &program());
        write(&root, "hd/Sora.png", b"sora");
        write(&root, "sd/A0000001.TXT", b"index");
        write(&root, "sd/OFFLINE0.TXT", b"munny");
        let stage = temp.path().join("stage");
        fs::create_dir(&stage).unwrap();
        Self {
            _temp: temp,
            stage,
            root,
            id: InstallationId::new(),
        }
    }

    fn prepare(&self, files: &[File<'_>]) -> Result<PreparedFiles, Error> {
        let (plan, content) = plan(self.id, files);
        LooseFilesAdapter::open("kh-coded", &self.root, self.id, &mut |_| true)?.prepare(
            &plan,
            &content,
            &self.stage,
            &mut |_| true,
        )
    }

    fn install(&self, files: &[File<'_>]) {
        let prepared = self.prepare(files).unwrap();
        prepared.install(&mut |_| InstallControl::Continue).unwrap();
    }

    fn restore(&self) {
        let mut installer = FileInstaller::open(&self.root, self.id).unwrap();
        installer.set_shared_files(shared_file);
        for journal in installer.transactions().unwrap() {
            installer
                .rollback(journal.id, &mut |_| InstallControl::Continue)
                .unwrap();
        }
        installer.prune_rolled_back().unwrap();
    }

    fn files(&self) -> Vec<(String, Vec<u8>)> {
        let mut files = snapshot(&self.root);
        files.retain(|name, _| !name.starts_with(".moogle"));
        files.into_iter().collect()
    }
}

#[test]
fn the_original_files_come_back() {
    let game = Game::new();
    assert_eq!(game_at(&game.root), Some("kh-coded"));
    let before = game.files();
    game.install(&[
        ("mod.low", "hd/sora.png", b"low"),
        ("mod.low", "lang/es/text.txt", b"text"),
        ("mod.low", "sd/A0000001.TXT", b"index"),
        ("mod.top", "hd/SORA.PNG", b"top"),
    ]);
    assert_eq!(read(&game.root, "hd/Sora.png"), "top");
    assert_eq!(read(&game.root, "lang/es/text.txt"), "text");
    game.restore();
    // Also the names, with their capital letters.
    assert_eq!(game.files(), before);
    assert!(!game.root.join("lang").exists());
}

#[test]
fn mods_use_the_names_of_the_game() {
    let game = Game::new();
    let prepared = game
        .prepare(&[
            ("mod.one", "HD/sora.PNG", b"one"),
            ("mod.one", "HD/New.png", b"new"),
            ("mod.one", "lang/es/one.txt", b"one"),
            ("mod.two", "LANG/ES/two.txt", b"two"),
        ])
        .unwrap();
    let changes = prepared.build().changes.iter();
    let names = changes.map(|change| change.destination.as_path().to_owned());
    let expected = [
        "hd/New.png",
        "hd/Sora.png",
        "lang/es/one.txt",
        "lang/es/two.txt",
    ];
    assert_eq!(
        names.collect::<BTreeSet<_>>(),
        expected.map(PathBuf::from).into()
    );
}

#[test]
fn equal_files_are_not_changed() {
    let game = Game::new();
    let prepared = game
        .prepare(&[("mod.same", "sd/A0000001.TXT", b"index")])
        .unwrap();
    assert!(prepared.build().changes.is_empty());
}

#[test]
fn an_update_of_the_game_is_kept() {
    let game = Game::new();
    game.install(&[
        ("mod.one", "hd/Sora.png", b"mod"),
        ("mod.one", "sd/A0000001.TXT", b"mod index"),
    ]);
    write(&game.root, "hd/Sora.png", b"sora 1.1");
    game.restore();
    assert_eq!(read(&game.root, "hd/Sora.png"), "sora 1.1");
    assert_eq!(read(&game.root, "sd/A0000001.TXT"), "index");
}

#[test]
fn programs_and_saved_games_are_refused() {
    let game = Game::new();
    for path in [
        "sd/OFFLINE0.TXT",
        "SD/offline0.txt",
        "KH coded.exe",
        "lang/run.exe",
        "settings.properties",
        "app/game.jar",
        "hd/con.png",
    ] {
        let error = game.prepare(&[("mod.bad", path, b"bad")]).err();
        assert!(
            matches!(error, Some(Error::Unsupported(_) | Error::Install(_))),
            "{path}: {error:?}"
        );
    }
    assert_eq!(read(&game.root, "sd/OFFLINE0.TXT"), "munny");
}

#[test]
fn only_the_files_of_the_mods_are_ours() {
    for path in [
        "hd/a.png",
        "sd\\A0000001.TXT",
        "lang/es/text.txt",
        "mods/Cloud (Moogle 00C1)",
        "KINGDOM HEARTS Melody of Memory_Data\\StreamingAssets\\AssetBundles\\scenes\\title",
    ] {
        assert!(is_managed_install_path(path), "{path}");
    }
    for path in [
        "mods/Mine",
        "mods",
        "mods2/Cloud (Moogle 00C1)",
        "KH coded.exe",
        "sd/OFFLINE0.TXT",
        "Image/en/bbs_first.pkg",
        "AssetBundles/scenes/title",
        "KINGDOM HEARTS Melody of Memory_Data/Plugins/x86_64/a.dll",
        "KINGDOM HEARTS Melody of Memory_Data/StreamingAssets/Sead/run.exe",
    ] {
        assert!(!is_managed_install_path(path), "{path}");
    }
}
