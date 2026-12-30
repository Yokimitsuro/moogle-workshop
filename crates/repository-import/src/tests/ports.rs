//! Mods of the PC ports of 358/2 Days and coded.

use moogle_domain::AssetTarget;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use tempfile::TempDir;

use super::fixture::{Repository, open_package, synthetic_rgba_png, write_legacy_zip};
use crate::archive::inspect_legacy_archive_with_progress;
use crate::error::ImportError;
use crate::prepared::PreparedRepository;

struct Download {
    folder: TempDir,
    file: PathBuf,
}

impl Download {
    fn new(name: &str, entries: &[(&str, &[u8])]) -> Self {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join(name);
        write_legacy_zip(&file, entries);
        Self { folder, file }
    }

    fn review(&self) -> Result<PreparedRepository, ImportError> {
        inspect_legacy_archive_with_progress(&self.file, self.folder.path(), &|_, _, _| {})
    }

    /// The paths in the game after importing it.
    fn targets(&self) -> Vec<String> {
        targets(&self.review().unwrap(), self.folder.path())
    }

    /// The games of the imported mod, with the paths in each one.
    fn games(&self) -> Vec<(String, Vec<String>)> {
        games(&self.review().unwrap(), self.folder.path())
    }
}

/// The paths in the only game of a mod.
fn targets(prepared: &PreparedRepository, folder: &Path) -> Vec<String> {
    let mut games = games(prepared, folder);
    assert_eq!(games.len(), 1);
    games.remove(0).1
}

fn games(prepared: &PreparedRepository, folder: &Path) -> Vec<(String, Vec<String>)> {
    let imported = prepared.finish(&folder.join("packages"), None).unwrap();
    let package = open_package(&imported.package_path);
    let variants = package.manifest().variants.iter().map(|variant| {
        let paths = variant.operations.iter().map(|one| match one.target() {
            AssetTarget::Path(path) => path.to_string(),
            other => panic!("expected a file, found {other:?}"),
        });
        (variant.games[0].to_string(), paths.collect())
    });
    variants.collect()
}

fn project(game: &str, path: &str, hash: &str) -> String {
    format!(
        "# Kingdom Hearts DS Project Editor - mod\r\ntitle: Playable Friend\r\nauthor: Someone\r\n\
         description: A test.\r\ngame: {game}\r\ngameName: Test Game\r\nversion: 0\r\n\
         icon: Icon.png\r\nassets:\r\n  - path: {path}\r\n    size: 4\r\n    hash: {hash}\r\n"
    )
}

#[test]
fn a_project_replaces_the_files_of_the_game() {
    let hash = format!("{:x}", Sha256::digest(b"file"));
    let recipe = project("YKGP", "root/UI/cm/cm.p2", &hash);
    let icon = synthetic_rgba_png();
    let download = Download::new(
        "friend.days",
        &[
            ("mod.yml", recipe.as_bytes()),
            ("Icon.png", &icon),
            ("root/UI/cm/cm.p2", b"file"),
        ],
    );
    let prepared = download.review().unwrap();
    let review = prepared.review();
    assert_eq!(review.title, "Playable Friend");
    assert_eq!(review.author.as_deref(), Some("Someone"));
    assert_eq!(review.detected_game.as_deref(), Some("kh-358-2-days-port"));
    assert_eq!(review.other_games, ["kh-358-2-days"]);
    assert_eq!(review.files, ["files/UI/cm/cm.p2"]);
    assert!(review.can_import && review.icon.is_some());
    assert!(review.warnings.is_empty(), "{:?}", review.warnings);
    // The same mod is for the port, in its own folder, and for the ROM of the DS game.
    let games = download.games();
    let [(port, in_port), (ds, in_rom)] = games.as_slice() else {
        panic!("expected two games, found {games:?}");
    };
    assert_eq!(
        (port.as_str(), ds.as_str()),
        ("kh-358-2-days-port", "kh-358-2-days")
    );
    assert_eq!(in_port.len(), 1);
    assert!(in_port[0].starts_with("mods/Playable Friend (Moogle "));
    assert!(in_port[0].ends_with(")/files/UI/cm/cm.p2"));
    assert_eq!(in_rom, &["UI/cm/cm.p2"]);
}

#[test]
fn a_project_of_recoded_is_only_for_the_ds_game() {
    let hash = format!("{:x}", Sha256::digest(b"file"));
    let recipe = project("BK9E", "root/ui/btl/btlui.p2", &hash);
    let icon = synthetic_rgba_png();
    let entries: [(&str, &[u8]); 3] = [
        ("mod.yml", recipe.as_bytes()),
        ("Icon.png", &icon),
        ("root/ui/btl/btlui.p2", b"file"),
    ];
    let download = Download::new("outfit.recoded", &entries);
    let prepared = download.review().unwrap();
    let review = prepared.review();
    assert_eq!(review.detected_game.as_deref(), Some("kh-recoded"));
    assert!(review.can_import && review.other_games.is_empty());
    assert!(review.warnings.is_empty(), "{:?}", review.warnings);
    let expected = ("kh-recoded".to_owned(), vec!["ui/btl/btlui.p2".to_owned()]);
    assert_eq!(download.games(), [expected]);
}

#[test]
fn a_project_must_be_complete_and_for_these_games() {
    let hash = format!("{:x}", Sha256::digest(b"file"));
    let review = |recipe: &str| {
        let entries: [(&str, &[u8]); 2] = [
            ("mod.yml", recipe.as_bytes()),
            ("root/UI/cm/cm.p2", b"file"),
        ];
        Download::new("friend.days", &entries).review().map(|_| ())
    };
    let changed = project("YKGP", "root/UI/cm/cm.p2", &"0".repeat(64));
    assert!(matches!(review(&changed), Err(ImportError::Damaged(_))));
    let missing = project("YKGP", "root/UI/other.p2", &hash);
    assert!(matches!(
        review(&missing),
        Err(ImportError::MissingSource(_))
    ));
    let other = project("ABCP", "root/UI/cm/cm.p2", &hash);
    assert!(matches!(
        review(&other),
        Err(ImportError::OtherDsGame(name)) if name == "Test Game"
    ));
    let program = project("YKGP", "arm9.bin", &hash);
    assert!(matches!(review(&program), Err(ImportError::MissingFiles)));
}

#[test]
fn a_mod_of_days_is_described_by_its_own_file() {
    let ini =
        b"# comment\nid = test.friend\nname = Friend (test)\nauthor = Jos\xe9\nkind = gameplay\n";
    let download = Download::new(
        "download-1.zip",
        &[
            ("Friend/mod.ini", ini),
            ("Friend/README.md", b"text"),
            ("Friend/scripts/main.lua", b"print('hello')"),
            ("Friend/native/friend.dll", b"MZ"),
            ("Friend/tools/setup.exe", b"MZ"),
        ],
    );
    let prepared = download.review().unwrap();
    let review = prepared.review();
    assert_eq!(review.title, "Friend (test)");
    assert_eq!(review.author.as_deref(), Some("José"));
    assert_eq!(
        review.files,
        ["mod.ini", "native/friend.dll", "scripts/main.lua"]
    );
    assert_eq!(review.scripts.len(), 1);
    assert_eq!(review.warnings.len(), 2, "{:?}", review.warnings);
    assert!(download.targets()[0].starts_with("mods/Friend test (Moogle "));
}

#[test]
fn a_mod_of_coded_changes_its_folders() {
    let download = Download::new(
        "Other Hero.zip",
        &[
            ("HD/a.png", b"picture"),
            ("lang/es.txt", b"text"),
            ("sd/A0000001.TXT", b"index"),
            ("sd/OFFLINE0.TXT", b"munny"),
            ("leeme.txt", b"text"),
        ],
    );
    let prepared = download.review().unwrap();
    let review = prepared.review();
    assert_eq!(review.title, "Other Hero");
    assert_eq!(review.detected_game.as_deref(), Some("kh-coded"));
    assert_eq!(review.warnings.len(), 1);
    assert_eq!(
        download.targets(),
        ["hd/a.png", "lang/es.txt", "sd/A0000001.TXT"]
    );
}

#[test]
fn a_repository_can_have_the_folders_of_a_mod() {
    let repository = Repository::folder()
        .file("README.md", "text")
        .file("missions/one.ini", "text")
        .file(".github/workflows/build.yml", "text");
    let package = repository.package(None);
    assert_eq!(package.manifest().name, "mod");
    assert_eq!(package.manifest().variants[0].operations.len(), 1);
    assert!(
        Repository::folder()
            .file("src/main.rs", "")
            .import(None)
            .is_err()
    );
}

#[test]
fn a_recipe_can_also_be_for_a_port() {
    let recipe = |target: &str| {
        format!(
            "title: Friend\ngame: khcoded\nassets:\n- name: {target}\n  method: copy\n  \
             source:\n  - name: a.bin\n"
        )
    };
    let repository = |target: &str| Repository::new(&recipe(target)).file("a.bin", "file");
    assert!(repository("hd/a.png").import(None).is_ok());
    for refused in ["app/game.jar", "sd/OFFLINE0.TXT", "hd/run.exe"] {
        assert!(matches!(
            repository(refused).import(None),
            Err(ImportError::NotForThisGame(_))
        ));
    }
}
