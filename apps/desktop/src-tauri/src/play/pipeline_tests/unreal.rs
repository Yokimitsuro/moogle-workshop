use moogle_adapter_unreal_pak::{
    BBS_02_GAME, KH3_GAME, edition_for_game as unreal_edition_for_game,
};
use moogle_domain::{EditionId, GameId, ProfileId};
use moogle_library::ModLibrary;
use moogle_mod_package::{MANIFEST_NAME, ModPackage, PackageLimits};
use moogle_profile_planner::package_record;
use moogle_transaction::FileInstaller;
use sha2::{Digest as _, Sha256};
use std::fs;
use std::io::Write as _;
use std::path::PathBuf;
use tempfile::TempDir;
use zip::write::SimpleFileOptions;

use super::fixture::pe;
use crate::library::storage::PreparedFolders;
use crate::play::Result;
use crate::play::apply::{Preparation, Request};
use crate::play::jobs::Job;
use crate::play::launch::prepare_for_play;
use crate::play::status::status;

struct UnrealFixture {
    _temp: TempDir,
    root: PathBuf,
    stage: PathBuf,
    library: ModLibrary,
    profile: ProfileId,
    job: Job,
    game: &'static str,
    bytes: Vec<u8>,
}

impl UnrealFixture {
    fn new(game: &'static str) -> Self {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("game");
        let stage = temp.path().join("stage");
        fs::create_dir_all(&root).unwrap();
        fs::create_dir(&stage).unwrap();
        match game {
            BBS_02_GAME => {
                fs::write(
                    root.join("KINGDOM HEARTS HD 2.8 Final Chapter Prologue.exe"),
                    pe(),
                )
                .unwrap();
                let directory = root.join("KINGDOM HEARTS 0.2 Birth by Sleep");
                fs::create_dir_all(directory.join("Binaries/Win64")).unwrap();
                fs::create_dir_all(directory.join("Content/Paks")).unwrap();
                fs::write(
                    directory.join("Binaries/Win64/KINGDOM HEARTS 0.2 Birth by Sleep.exe"),
                    pe(),
                )
                .unwrap();
            }
            KH3_GAME => {
                let directory = root.join("KINGDOM HEARTS III");
                fs::create_dir_all(directory.join("Binaries/Win64")).unwrap();
                fs::create_dir_all(directory.join("Content/Paks")).unwrap();
                fs::write(
                    directory.join("Binaries/Win64/KINGDOM HEARTS III.exe"),
                    pe(),
                )
                .unwrap();
            }
            _ => unreachable!(),
        }
        let bytes = b"synthetic desktop unreal package".to_vec();
        let source = temp.path().join("source.pak");
        fs::write(&source, &bytes).unwrap();
        let digest = format!("{:x}", Sha256::digest(&bytes));
        let wrapped = crate::imports::unreal_pak::wrap(
            &source,
            &digest,
            bytes.len() as u64,
            "https://mods.example/synthetic.pak",
            game,
            temp.path(),
            &|_, _| {},
        )
        .unwrap();
        let package = ModPackage::open(&wrapped.path, &PackageLimits::default()).unwrap();
        package.verify_all().unwrap();
        let record = package_record(&package);
        let key = record.key.clone();
        let mut library = ModLibrary::default();
        library.import_package(record).unwrap();
        let profile = library
            .create_game_profile(
                "Unreal test",
                EditionId::new(unreal_edition_for_game(game).unwrap()).unwrap(),
                GameId::new(game).unwrap(),
            )
            .unwrap();
        library
            .assign_mod(profile, key.clone(), "unreal-pak", 1)
            .unwrap();
        library.set_mod_enabled(profile, &key.mod_id, true).unwrap();
        Self {
            _temp: temp,
            root,
            stage,
            library,
            profile,
            job: Job::new("test".into(), true),
            game,
            bytes,
        }
    }

    /// A mod that replaces a video.
    fn add_movie(&mut self, target: &str, bytes: &[u8]) {
        let manifest = format!(
            r#"format_version = 4
id = "test.movie"
name = "Movie"
version = "1.0.0"
authors = ["Tests"]
[[variants]]
id = "default"
games = ["{game}"]
editions = ["{edition}"]
[[variants.operations]]
kind = "replace"
target = {{ path = "{target}" }}
source = "content/movie.usm"
size = {size}
sha256 = "{digest:x}"
"#,
            game = self.game,
            edition = unreal_edition_for_game(self.game).unwrap(),
            size = bytes.len(),
            digest = Sha256::digest(bytes),
        );
        let path = self._temp.path().join("movie.khmod");
        let mut zip = zip::ZipWriter::new(fs::File::create(&path).unwrap());
        for (name, contents) in [
            (MANIFEST_NAME, manifest.as_bytes()),
            ("content/movie.usm", bytes),
        ] {
            zip.start_file(name, SimpleFileOptions::default()).unwrap();
            zip.write_all(contents).unwrap();
        }
        zip.finish().unwrap();
        let package = ModPackage::open(path, &PackageLimits::default()).unwrap();
        let record = package_record(&package);
        let key = record.key.clone();
        self.library.import_package(record).unwrap();
        let (library, profile) = (&mut self.library, self.profile);
        library
            .assign_mod(profile, key.clone(), "default", 2)
            .unwrap();
        library.set_mod_enabled(profile, &key.mod_id, true).unwrap();
    }

    /// Changes the content of the first mod, but not its size.
    fn damage_the_mod(&self) {
        let path = &self.library.packages[0].path;
        let mut package = fs::read(path).unwrap();
        let start = package
            .windows(self.bytes.len())
            .position(|bytes| bytes == self.bytes)
            .unwrap();
        package[start] ^= 1;
        fs::write(path, package).unwrap();
    }

    fn prepare(&self, profile: Option<ProfileId>) -> Result<Preparation> {
        let request = Request {
            library: &self.library,
            profile,
            root: &self.root,
            stage: &self.stage,
            prepared: &PreparedFolders::default(),
            job: &self.job,
            prefer_direct_overlays: false,
            consent: None,
            approved: None,
        };
        prepare_for_play(&request, self.game, &mut || Ok(()))
    }

    fn play(&self, profile: Option<ProfileId>) {
        let prepared = self.prepare(profile).unwrap();
        assert!(matches!(prepared, Preparation::Ready));
    }
}

#[test]
fn unreal_play_applies_reuses_and_restores_profiles_for_both_games() {
    for game in [BBS_02_GAME, KH3_GAME] {
        let fixture = UnrealFixture::new(game);
        fixture.play(Some(fixture.profile));
        let first = status(&fixture.root).unwrap();
        assert_eq!(first.transactions.len(), 1);
        assert_eq!(first.transactions[0].files.len(), 1);
        assert!(moogle_adapter_unreal_pak::is_managed_install_path(
            &first.transactions[0].files[0]
        ));
        let installed = fixture.root.join(&first.transactions[0].files[0]);
        assert_eq!(fs::read(&installed).unwrap(), fixture.bytes);

        fixture.play(Some(fixture.profile));
        assert_eq!(
            status(&fixture.root).unwrap().transactions[0].id,
            first.transactions[0].id
        );

        fixture.play(None);
        assert!(status(&fixture.root).unwrap().transactions.is_empty());
        assert!(
            FileInstaller::open_existing(&fixture.root)
                .unwrap()
                .unwrap()
                .transactions()
                .unwrap()
                .is_empty()
        );
        assert!(!installed.exists());
    }
}

/// A mod can have gigabytes, so it is only read when its files are going to be used.
#[test]
fn an_installed_mod_is_not_read_again() {
    let mut fixture = UnrealFixture::new(BBS_02_GAME);
    fixture.play(Some(fixture.profile));
    let installed = status(&fixture.root).unwrap().transactions[0].files.clone();
    fixture.damage_the_mod();
    fixture.play(Some(fixture.profile));

    let target = "KINGDOM HEARTS 0.2 Birth by Sleep/Content/CriMovie/main/dt/a.usm";
    let movie = fixture.root.join(target);
    fs::create_dir_all(movie.parent().unwrap()).unwrap();
    fs::write(&movie, b"original").unwrap();
    fixture.add_movie(target, b"voices");
    assert!(fixture.prepare(Some(fixture.profile)).is_err());
    assert_eq!(
        status(&fixture.root).unwrap().transactions[0].files,
        installed
    );
    assert_eq!(fs::read(&movie).unwrap(), b"original");
}

#[test]
fn a_video_comes_back_after_checking_the_game_in_its_store() {
    let mut fixture = UnrealFixture::new(BBS_02_GAME);
    let target = "KINGDOM HEARTS 0.2 Birth by Sleep/Content/CriMovie/main/dt/a.usm";
    let movie = fixture.root.join(target);
    fs::create_dir_all(movie.parent().unwrap()).unwrap();
    fs::write(&movie, b"original").unwrap();
    fixture.add_movie(target, b"voices");

    fixture.play(Some(fixture.profile));
    assert_eq!(fs::read(&movie).unwrap(), b"voices");
    assert_eq!(
        status(&fixture.root).unwrap().transactions[0].files.len(),
        2
    );

    fs::write(&movie, b"original").unwrap();
    fixture.play(Some(fixture.profile));
    assert_eq!(fs::read(&movie).unwrap(), b"voices");

    fs::write(&movie, b"new version of the game").unwrap();
    fixture.play(None);
    assert_eq!(fs::read(&movie).unwrap(), b"new version of the game");
    assert!(status(&fixture.root).unwrap().transactions.is_empty());
}
