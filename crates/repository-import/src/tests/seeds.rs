//! The mods of Archipelago, which do not say their game or what they need.

use moogle_mod_package::ModPackage;
use std::fs;
use std::path::{Path, PathBuf};
use tempfile::TempDir;

use super::fixture::{open_package, write_legacy_zip};
use crate::archive::inspect_legacy_archive_with_progress;
use crate::error::ImportError;
use crate::prepared::PreparedRepository;

const MOD: &[u8] = b"title: Archipelago Seed - Ana\nassets:\n- name: a.bin\n  method: copy\n  source:\n  - name: a.bin\n";

fn details(game: &str) -> Vec<u8> {
    let text = format!(
        r#"{{"game": "{game}", "player": 1, "player_name": "Ana", "server": "", "version": 7}}"#
    );
    text.into_bytes()
}

struct Files {
    folder: TempDir,
}

impl Files {
    fn new() -> Self {
        Self {
            folder: tempfile::tempdir().unwrap(),
        }
    }

    fn zip(&self, name: &str, files: &[(&str, &[u8])]) -> PathBuf {
        let path = self.folder.path().join(name);
        write_legacy_zip(&path, files);
        path
    }

    fn seed(&self, name: &str, game: &str) -> PathBuf {
        let details = details(game);
        let files: [(&str, &[u8]); 3] = [
            ("mod.yml", MOD),
            ("a.bin", b"a"),
            ("archipelago.json", &details),
        ];
        self.zip(name, &files)
    }

    fn inspect(&self, path: &Path) -> Result<PreparedRepository, ImportError> {
        let staging = self.folder.path().join("staging");
        inspect_legacy_archive_with_progress(path, &staging, &|_, _, _| {})
    }

    fn package(&self, seed: &PreparedRepository) -> ModPackage {
        let packages = self.folder.path().join("packages");
        open_package(&seed.finish(&packages, None).unwrap().package_path)
    }
}

#[test]
fn a_seed_says_its_player_its_game_and_the_mods_that_it_needs() {
    let files = Files::new();
    for (name, game, needed) in [
        (
            "Kingdom Hearts 2",
            "kh2-final-mix",
            &[
                "github.com/KH2FM-Mods-Num/GoA-ROM-Edition",
                "codeberg.org/TopazTK/KH2-ArchipelagoEnablers",
                "github.com/JaredWeakStrike/APCompanion",
            ][..],
        ),
        (
            "Kingdom Hearts",
            "kh1-final-mix",
            &[
                "github.com/gaithern/KH1-LUA-LIBRARY",
                "github.com/gaithern/KH1-RANDOMIZER",
            ],
        ),
        (
            "Kingdom Hearts Birth by Sleep",
            "kh-birth-by-sleep-final-mix",
            &["github.com/gaithern/KH-BBS-AP-LUA"],
        ),
    ] {
        let seed = files.inspect(&files.seed("seed.zip", name)).unwrap();
        let review = seed.review();
        assert_eq!(review.detected_game.as_deref(), Some(game));
        assert_eq!(review.seed.as_ref().unwrap().player, "Ana");
        let urls = review.dependencies.iter().map(|needed| &needed.url);
        let expected = needed.iter().map(|url| format!("https://{url}"));
        assert!(urls.eq(expected.collect::<Vec<_>>().iter()));
        // The player can take them out of a profile, for example to use others that do the same.
        let package = files.package(&seed);
        let dependencies = &package.manifest().dependencies;
        assert!(dependencies.iter().all(|needed| needed.optional));
        let ids = dependencies.iter().map(|needed| needed.id.to_string());
        let expected = needed.iter().map(|url| {
            format!(
                "external.{}.{game}",
                url.replace('/', ".").to_ascii_lowercase()
            )
        });
        assert!(ids.eq(expected));
    }
}

#[test]
fn other_mods_are_not_seeds() {
    let files = Files::new();
    let other_game = files
        .inspect(&files.seed("other.zip", "Another Game"))
        .unwrap();
    assert!(other_game.review().seed.is_none());
    assert!(other_game.review().detected_game.is_none());
    // The tools of Archipelago have a file with the same name.
    let world: [(&str, &[u8]); 3] = [
        ("mod.yml", MOD),
        ("a.bin", b"a"),
        ("archipelago.json", br#"{"game": "Kingdom Hearts 2"}"#),
    ];
    let world = files.inspect(&files.zip("world.zip", &world)).unwrap();
    assert!(world.review().seed.is_none());
    assert!(world.review().dependencies.is_empty());
}

#[test]
fn the_seed_can_be_inside_the_file_of_the_whole_game() {
    let files = Files::new();
    let alone = files.seed("AP-1-P1-Ana.zip", "Kingdom Hearts 2");
    let second = files.seed("AP-1-P2-Ana.zip", "Kingdom Hearts");
    let other = files.seed("AP-1-P3-Ana.zip", "Another Game");
    let [alone_bytes, second, other] =
        [&alone, &second, &other].map(|path| fs::read(path).unwrap());
    let whole = files.zip(
        "AP_1.zip",
        &[
            ("AP_1.archipelago", b"data"),
            ("AP-1-P1-Ana.zip", &alone_bytes),
            ("AP-1-P3-Ana.zip", &other),
            ("broken.zip", b"not a ZIP"),
        ],
    );
    let found = files.inspect(&whole).unwrap();
    assert_eq!(found.review().seed.as_ref().unwrap().player, "Ana");
    // It is the same mod as without the other file.
    let id = |seed| files.package(seed).manifest().id.to_string();
    assert_eq!(id(&found), id(&files.inspect(&alone).unwrap()));

    let several = files.zip(
        "AP_2.zip",
        &[
            ("AP-1-P1-Ana.zip", &alone_bytes),
            ("AP-1-P2-Ana.zip", &second),
        ],
    );
    assert!(matches!(
        files.inspect(&several),
        Err(ImportError::SeveralSeeds)
    ));
}

#[test]
fn an_old_seed_is_not_a_mod() {
    let files = Files::new();
    let details = details("Kingdom Hearts");
    let old = files.zip(
        "old.zip",
        &[("settings.json", b"{}"), ("archipelago.json", &details)],
    );
    assert!(matches!(
        files.inspect(&old),
        Err(ImportError::SeedWithoutMod)
    ));
}
