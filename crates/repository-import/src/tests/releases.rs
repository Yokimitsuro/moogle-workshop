//! Mods whose large files are in a release.

use moogle_domain::{AssetTarget, PatchAction};
use moogle_mod_package::ModPackage;
use moogle_source_download::{Release, ReleaseError, ReleaseFile, Releases};
use sha2::{Digest, Sha256};
use std::cell::{Cell, RefCell};
use std::fs;
use std::io::{Cursor, Read, Write};
use std::ops::Range;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;
use tempfile::TempDir;
use url::Url;
use zip::write::SimpleFileOptions;

use super::fixture::open_package;
use crate::error::ImportError;
use crate::manifest::parse;
use crate::prepared::{DetachedRepository, ImportProgress, PreparedRepository};
use crate::release::Fetcher;
use crate::review::{RepositoryReview, prepare_checkout};

const PAGE: &str = "https://github.com/Aqua/Voices";
const SONGS: &str = "KINGDOM HEARTS Melody of Memory_Data/StreamingAssets";
const MOVIES: &str = "KINGDOM HEARTS 0.2 Birth by Sleep/Content/CriMovie";

/// A repository with a release, and the computer of a player.
pub(super) struct Mod {
    recipe: String,
    version: &'static str,
    published: Vec<(String, Vec<u8>)>,
    computer: TempDir,
    /// The name of each file that was asked for, and from which byte.
    asked: Mutex<Vec<(String, u64)>>,
    /// The connection is lost forever after sending these bytes.
    lost_after: AtomicU64,
}

pub(super) fn zip(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    for (name, contents) in files {
        zip.start_file(*name, options).unwrap();
        zip.write_all(contents).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

impl Mod {
    pub(super) fn new(recipe: &str) -> Self {
        Self {
            recipe: recipe.to_owned(),
            version: "v1",
            published: Vec::new(),
            computer: tempfile::tempdir().unwrap(),
            asked: Mutex::default(),
            lost_after: AtomicU64::new(u64::MAX),
        }
    }

    pub(super) fn publish(mut self, name: &str, contents: &[u8]) -> Self {
        self.published.push((name.to_owned(), contents.to_vec()));
        self
    }

    fn asked(&self) -> MutexGuard<'_, Vec<(String, u64)>> {
        self.asked.lock().unwrap()
    }

    fn contents(&self, name: &str) -> &[u8] {
        let mut published = self.published.iter();
        &published.find(|(other, _)| other == name).unwrap().1
    }

    fn inspect(&self, page: &str) -> Result<DetachedRepository, ImportError> {
        let checkout = tempfile::tempdir_in(self.computer.path()).unwrap();
        fs::write(checkout.path().join("mod.yml"), &self.recipe).unwrap();
        fs::write(checkout.path().join("small.bin"), "small").unwrap();
        // It could only be a trick.
        fs::create_dir(checkout.path().join(".moogle-release")).unwrap();
        fs::write(checkout.path().join(".moogle-release/index.json"), "{}").unwrap();
        let commit = "0123456789abcdef".to_owned();
        let url = Url::parse(page).unwrap();
        prepare_checkout(checkout, url, commit, self, &|_, _, _| ()).map(PreparedRepository::detach)
    }

    fn review(&self) -> Result<RepositoryReview, ImportError> {
        self.inspect(PAGE).map(|found| found.review)
    }

    fn import(
        &self,
        installed: &[PathBuf],
        progress: ImportProgress<'_>,
    ) -> Result<ModPackage, ImportError> {
        let found = self.inspect(PAGE)?;
        assert!(found.review.can_import, "{:?}", found.review.warnings);
        self.bring(&found, installed, progress)
    }

    /// Imports the mod with only some of its optional parts.
    fn import_parts(&self, names: &[&str]) -> Result<ModPackage, ImportError> {
        let mut found = self.inspect(PAGE)?;
        let options = found.review.options.iter();
        let options = options.filter(|option| names.contains(&option.name.as_str()));
        let options: Vec<_> = options.map(|option| option.id.clone()).collect();
        found.choose_options(&options)?;
        self.bring(&found, &[], &|_, _, _| ())
    }

    fn bring(
        &self,
        found: &DetachedRepository,
        installed: &[PathBuf],
        progress: ImportProgress<'_>,
    ) -> Result<ModPackage, ImportError> {
        self.asked().clear();
        let fetcher = Fetcher {
            source: self,
            pause: Duration::ZERO,
            downloads: self.computer.path(),
            installed,
            progress,
        };
        fetcher.fetch(found.release.as_ref().unwrap(), &found.checkout)?;
        let packages = self.computer.path().join("packages");
        let imported = found.finish(&packages, None, &|_, _, _| ())?;
        Ok(open_package(&imported.package_path))
    }

    pub(super) fn package(&self) -> ModPackage {
        self.import(&[], &|_, _, _| ()).unwrap()
    }

    fn waiting_downloads(&self) -> usize {
        let folders = fs::read_dir(self.computer.path()).unwrap();
        let names = folders.map(|folder| folder.unwrap().file_name().into_string().unwrap());
        names.filter(|name| name.starts_with("download-")).count()
    }
}

impl Releases for Mod {
    fn last(&self, repository: &str) -> Result<Release, ReleaseError> {
        assert_eq!(repository, "Aqua/Voices");
        let files = self.published.iter().map(|(name, contents)| {
            format!(
                r#"{{"name":"{name}","size":{},"digest":"sha256:{:x}","browser_download_url":"{PAGE}/releases/download/{}/{name}"}}"#,
                contents.len(),
                Sha256::digest(contents),
                self.version,
            )
        });
        let files = files.collect::<Vec<_>>().join(",");
        let version = self.version;
        Release::read(
            format!(
                r#"{{"tag_name":"{version}","html_url":"{PAGE}/releases/tag/{version}","assets":[{files}]}}"#
            )
            .as_bytes(),
        )
    }

    fn open(&self, file: &ReleaseFile, part: Range<u64>) -> Result<Box<dyn Read>, ReleaseError> {
        self.asked().push((file.name.clone(), part.start));
        let rest = self.contents(&file.name)[part.start as usize..].to_vec();
        let left = self.lost_after.load(Ordering::Relaxed);
        let after = left.saturating_sub(rest.len() as u64);
        self.lost_after.store(after, Ordering::Relaxed);
        if left == 0 {
            return Err(ReleaseError::Unreachable("no internet".into()));
        }
        Ok(Box::new(Cursor::new(rest).take(left)))
    }
}

/// The places of the files that are always used, and the ones of each option.
fn places(package: &ModPackage) -> (Vec<String>, Vec<(String, Vec<String>)>) {
    let place = |target: AssetTarget| match target {
        AssetTarget::Path(path) => path.to_string(),
        other => panic!("expected a file, found {other:?}"),
    };
    let variant = &package.manifest().variants[0];
    let always = variant.operations.iter().map(|one| place(one.target()));
    let options = variant.optional_groups.iter().map(|group| {
        let files = group.operations.iter().map(|one| place(one.target()));
        (group.name.clone(), files.collect())
    });
    (always.collect(), options.collect())
}

fn melody() -> Mod {
    Mod::new(
        "title: Voices\ngame: khmom\ndownload:\n- data-*.zip\n- file: data-songs.zip\n  option: English songs\n",
    )
    .publish(
        "data-1.zip",
        &zip(&[
            ("Voices/AssetBundles/scenes/title", b"title"),
            ("Voices/Setup.exe", &[9; 500_000]),
        ]),
    )
    .publish("data-2.zip", &zip(&[("Data/table.bin", &[7; 200_000])]))
    .publish("data-songs.zip", &zip(&[("sead/bgm/song.bytes", b"song")]))
    .publish("Setup.exe", b"never downloaded")
}

#[test]
fn the_files_of_a_release_are_enough() {
    let melody = melody();
    let review = melody.review().unwrap();
    let size = |name| melody.contents(name).len() as u64;
    assert_eq!(
        review.download_size,
        size("data-1.zip") + size("data-2.zip") + size("data-songs.zip")
    );
    assert_eq!(review.files, ["data-1.zip", "data-2.zip", "data-songs.zip"]);
    let package = melody.package();
    let (always, options) = places(&package);
    assert_eq!(
        always,
        [
            format!("{SONGS}/AssetBundles/scenes/title"),
            format!("{SONGS}/Data/table.bin")
        ]
    );
    let song = format!("{SONGS}/Sead/bgm/song.bytes");
    assert_eq!(options, [("English songs".to_owned(), vec![song])]);
    // The installer that came with the files is not downloaded.
    let read = melody.asked();
    assert_eq!(
        read.iter().filter(|(name, _)| name == "data-1.zip").count(),
        2
    );
    drop(read);
    assert!(melody.asked().iter().all(|(name, _)| name != "Setup.exe"));
    assert_eq!(melody.waiting_downloads(), 0);
}

#[test]
fn the_unreal_games_get_their_paks_and_videos() {
    let voices = Mod::new("title: Voices\ngame: kh0.2\ndownload: '*'\n")
        .publish("Voices_P.pak", b"voices")
        .publish(
            "videos.zip",
            &zip(&[
                ("CriMovie/main/dt/a.usm", b"video"),
                ("CriMovie/run.exe", b"program"),
                ("readme.txt", b"thanks"),
            ]),
        );
    let (always, _) = places(&voices.package());
    let pak = format!("unreal-pak/{:x}.pak", Sha256::digest(b"voices"));
    assert_eq!(always, [format!("{MOVIES}/main/dt/a.usm"), pak]);
}

#[test]
fn a_list_of_changes_can_name_the_files_of_the_release() {
    let recipe = "title: Videos\ngame: kh1\ndownload:\n- opening.zip\n- file: ending.zip\n  option: New ending\nassets:\n- name: small.bin\n  method: copy\n  source:\n  - name: small.bin\n- name: a.bin\n  method: copy\n  source:\n  - name: Videos/A.bin\n- name: b.bin\n  method: copy\n  source:\n  - name: videos/b.bin\n";
    let videos = Mod::new(recipe)
        .publish("opening.zip", &zip(&[("videos/a.bin", b"opening")]))
        .publish("ending.zip", &zip(&[("videos/b.bin", b"ending")]));
    let (always, options) = places(&videos.package());
    assert_eq!(always, ["small.bin", "a.bin"]);
    assert_eq!(options, [("New ending".to_owned(), vec!["b.bin".into()])]);
}

#[test]
fn a_download_goes_on_another_day() {
    let first = vec![1; 300_000];
    let second = vec![2; 300_000];
    let voices = Mod::new("game: khmom\ndownload: [voices.zip, table.zip]\n")
        .publish(
            "voices.zip",
            &zip(&[("Data/1.bin", &first), ("Data/2.bin", &second)]),
        )
        .publish("table.zip", &zip(&[("Data/3.bin", b"table")]));
    // Enough for the lists and the first file.
    voices
        .lost_after
        .store(262_144 + 1_000 + 310_000, Ordering::Relaxed);
    let lost = voices.import(&[], &|_, _, _| ());
    assert!(matches!(
        lost,
        Err(ImportError::Release(ReleaseError::Unreachable(_)))
    ));
    assert_eq!(voices.waiting_downloads(), 2);

    voices.lost_after.store(u64::MAX, Ordering::Relaxed);
    let last = RefCell::new((0, None));
    let package = voices.import(&[], &|stage, done, total| {
        if stage == "downloading" {
            *last.borrow_mut() = (done, total);
        }
    });
    assert_eq!(places(&package.unwrap()).0.len(), 3);
    // Only the second file was missing.
    assert_eq!(*last.borrow(), (300_005, Some(300_005)));
    let asked = voices.asked();
    let starts = asked.iter().filter(|(name, _)| name == "voices.zip");
    assert!(
        starts.clone().all(|(_, start)| *start > 300_000),
        "{asked:?}"
    );
}

#[test]
fn an_update_only_downloads_what_changed() {
    let large = vec![1; 400_000];
    let recipe = "game: khmom\ndownload: '*.zip'\n";
    let old = Mod::new(recipe).publish(
        "voices.zip",
        &zip(&[("Data/1.bin", &large), ("Data/2.bin", b"old")]),
    );
    let installed = old.package();
    let mut new = Mod::new(recipe).publish(
        "voices.zip",
        &zip(&[
            ("Data/2.bin", b"new"),
            ("Data/moved.bin", &large),
            ("Data/3.bin", b"more"),
        ]),
    );
    new.version = "v2";
    let total = Cell::new(None);
    let package = new
        .import(&[installed.path().to_owned()], &|stage, _, all| {
            if stage == "downloading" {
                total.set(all);
            }
        })
        .unwrap();
    assert_eq!(total.get(), Some(7));
    assert_eq!(places(&package).0.len(), 3);
    assert_ne!(package.manifest().version, installed.manifest().version);
    let version = package.manifest().version.to_string();
    assert!(version.starts_with("0.0.0+git.0123456789ab."), "{version}");
    let mark = crate::version_mark("v2");
    assert!(version.contains(&format!(".{mark}.")), "{version}");
}

#[test]
fn an_unchanged_pak_is_not_downloaded_again() {
    let recipe = "game: kh3\ndownload: Voices_P.pak\n";
    let mut voices = Mod::new(recipe).publish("Voices_P.pak", b"voices");
    let installed = voices.package().path().to_owned();
    assert_eq!(voices.asked().len(), 1);
    voices.version = "v2";
    voices.import(&[installed], &|_, _, _| ()).unwrap();
    assert!(voices.asked().is_empty());
}

#[test]
fn a_damaged_download_is_not_used() {
    let mut contents = zip(&[("Data/1.bin", b"0123456789")]);
    let place = contents.windows(4).position(|bytes| bytes == b"0123");
    contents[place.unwrap()] = b'X';
    let voices = Mod::new("game: khmom\ndownload: voices.zip\n").publish("voices.zip", &contents);
    assert!(matches!(
        voices.import(&[], &|_, _, _| ()),
        Err(ImportError::Release(ReleaseError::Damaged))
    ));
}

#[test]
fn a_wrong_mod_says_what_is_missing() {
    let review = |recipe: &str| {
        let voices = Mod::new(recipe).publish("voices.zip", &zip(&[("readme.txt", b"thanks")]));
        voices.review()
    };
    let problem = |recipe: &str| {
        let found = review(recipe).unwrap();
        assert!(!found.can_import);
        found.warnings.join("\n")
    };
    assert!(problem("game: khrecoded\ndownload: voices.zip\n").contains("'assets'"));
    assert!(problem("download: voices.zip\n").contains("'game'"));
    assert!(matches!(
        review("game: khmom\ndownload: Voices.pak\n"),
        Err(ImportError::Release(ReleaseError::MissingFile(_)))
    ));
    assert!(matches!(
        melody().inspect("https://codeberg.org/Aqua/Voices"),
        Err(ImportError::OnlyFromGitHub)
    ));
    let useless = Mod::new("game: khmom\ndownload: voices.zip\n")
        .publish("voices.zip", &zip(&[("readme.txt", b"thanks")]));
    assert!(matches!(
        useless.import(&[], &|_, _, _| ()),
        Err(ImportError::NothingForThisGame(name)) if name == "voices.zip"
    ));
    // Without downloading the files there is no package.
    let melody = melody();
    let found = melody.inspect(PAGE).unwrap();
    let output = tempfile::tempdir().unwrap();
    assert!(matches!(
        found.finish(output.path(), None, &|_, _, _| ()),
        Err(ImportError::MissingFiles)
    ));
}

#[test]
fn the_download_can_be_a_name_or_a_list() {
    let download = |text: &str| parse(format!("title: A\n{text}").as_bytes());
    let named = |text: &str| {
        let wanted = download(text).unwrap().download.into_iter();
        wanted.map(|it| (it.file, it.option)).collect::<Vec<_>>()
    };
    assert_eq!(
        named("download: Voices.pak"),
        [("Voices.pak".to_owned(), None)]
    );
    assert_eq!(
        named("download:\n- a.zip\n- file: b.zip\n  option: ' Songs '"),
        [
            ("a.zip".to_owned(), None),
            ("b.zip".to_owned(), Some("Songs".to_owned()))
        ]
    );
    for wrong in [
        "download:",
        "download: []",
        "download: ''",
        "download: [1]",
        "download: {option: Songs}",
        "download: {file: a.zip, name: Songs}",
        "download: {file: a.zip, option: ''}",
        &format!("download: {{file: a.zip, option: {}}}", "long".repeat(20)),
    ] {
        assert!(
            matches!(download(wrong), Err(ImportError::Manifest(_))),
            "{wrong}"
        );
    }
}

/// The list of a ZIP is at its end, so the rest is not needed to read it.
#[test]
fn the_list_of_a_zip_is_read_without_its_files() {
    use crate::archive::checked_entries;
    use crate::release::Directory;

    let contents = zip(&[("Data/1.bin", &[1; 1000]), ("Data/2.bin", b"two")]);
    let whole = zip::ZipArchive::new(Cursor::new(&contents)).unwrap();
    let start = whole.central_directory_start() as usize;
    let directory = Directory::new(contents.len() as u64, &contents[start..]);
    let mut archive = zip::ZipArchive::new(directory).unwrap();
    let entries = checked_entries(&mut archive).unwrap();
    let sizes = entries
        .iter()
        .map(|entry| (entry.name.as_str(), entry.size));
    assert_eq!(
        sizes.collect::<Vec<_>>(),
        [("Data/1.bin", 1000), ("Data/2.bin", 3)]
    );
}

#[test]
fn only_the_chosen_parts_are_downloaded() {
    let recipe = "game: khmom\ndownload:\n- file: opening-*.zip\n  option: Opening\n- file: ending.zip\n  option: Ending\n- '*.zip'\n";
    let songs = Mod::new(recipe)
        .publish("voices.zip", &zip(&[("Data/voices.bin", b"voices")]))
        .publish("ending.zip", &zip(&[("Data/ending.bin", b"ending")]))
        .publish("opening-1.zip", &zip(&[("Data/opening1.bin", b"one")]))
        .publish("opening-2.zip", &zip(&[("Data/opening2.bin", b"two")]));
    let review = songs.review().unwrap();
    let size = |name| songs.contents(name).len() as u64;
    let options: Vec<_> = review
        .options
        .iter()
        .map(|it| (&*it.name, it.size))
        .collect();
    let opening = size("opening-1.zip") + size("opening-2.zip");
    assert_eq!(
        options,
        [("Opening", opening), ("Ending", size("ending.zip"))]
    );
    assert_eq!(
        review.download_size,
        opening + size("ending.zip") + size("voices.zip")
    );

    let parts = |names: &[&str]| {
        let package = songs.import_parts(names).unwrap();
        let (always, options) = places(&package);
        assert_eq!(always, [format!("{SONGS}/Data/voices.bin")]);
        let options = options.into_iter().map(|(name, files)| (name, files.len()));
        (
            package.manifest().version.to_string(),
            options.collect::<Vec<_>>(),
        )
    };
    let (none, options) = parts(&[]);
    assert!(options.is_empty());
    let asked = songs.asked().clone();
    assert!(
        asked.iter().all(|(name, _)| name == "voices.zip"),
        "{asked:?}"
    );
    let (one, options) = parts(&["Ending"]);
    assert_eq!(options, [("Ending".to_owned(), 1)]);
    let (both, options) = parts(&["Opening", "Ending"]);
    assert_eq!(options.len(), 2);
    assert_eq!(options.iter().map(|(_, files)| files).sum::<usize>(), 3);
    // They are different mods for the library.
    assert!(none != one && one != both);
}

#[test]
fn a_mod_with_only_optional_parts_needs_one() {
    let songs = Mod::new("game: khmom\ndownload: {file: song.zip, option: Song}\n")
        .publish("song.zip", &zip(&[("Data/song.bin", b"song")]));
    let nothing = songs.import_parts(&[]);
    assert!(matches!(nothing, Err(ImportError::NothingChosen)));
    assert_eq!(places(&songs.import_parts(&["Song"]).unwrap()).1.len(), 1);

    let recipe = "game: kh1\ndownload: {file: song.zip, option: Song}\nassets:\n- name: song.bin\n  method: copy\n  source:\n  - name: song.bin\n";
    let songs = Mod::new(recipe).publish("song.zip", &zip(&[("song.bin", b"song")]));
    let nothing = songs.import_parts(&[]);
    assert!(matches!(nothing, Err(ImportError::NothingChosen)));
    assert_eq!(places(&songs.import_parts(&["Song"]).unwrap()).1.len(), 1);
}

#[test]
fn the_values_of_a_preference_can_be_chosen() {
    let recipe = "game: kh1\npreferences:\n- title: Crown\n  key: crown\n  value: Gold\nassets:\n- name: a.bin\n  method: copy\n  condition: {key: crown, value: Gold}\n  source:\n  - name: small.bin\n- name: a.bin\n  method: copy\n  condition: {key: crown, value: Silver}\n  source:\n  - name: small.bin\n- name: b.bin\n  method: copy\n  condition: {key: crown, value: Silver}\n  source:\n  - name: small.bin\n";
    let options = Mod::new(recipe).review().unwrap().options;
    assert_eq!(options[0].group.as_deref(), Some("Crown"));
    let options: Vec<_> = options.iter().map(|it| (&*it.name, it.size)).collect();
    assert_eq!(options, [("Silver", 0)]);
}

fn opening_in_two_languages() -> Mod {
    let recipe = "title: Voices\ngame: kh0.2\ndownload:\n- voices.pak\n- {file: es.zip, option: In Spanish, group: Opening}\n- {file: fr.zip, option: In French, group: Opening}\n- {file: ending.zip, option: Ending}\n";
    let song = |contents: &[u8]| zip(&[("CriMovie/main/dt/OPA.usm", contents)]);
    let ending = zip(&[("CriMovie/main/dt/endroll.usm", b"ending")]);
    Mod::new(recipe)
        .publish("voices.pak", b"voices")
        .publish("es.zip", &song(b"spanish"))
        .publish("fr.zip", &song(b"french"))
        .publish("ending.zip", &ending)
}

#[test]
fn the_parts_of_a_group_exclude_each_other() {
    let opening = opening_in_two_languages();
    let options = opening.review().unwrap().options;
    let groups = options.iter().map(|it| (&*it.name, it.group.as_deref()));
    let expected = [
        ("In Spanish", Some("Opening")),
        ("In French", Some("Opening")),
        ("Ending", None),
    ];
    assert_eq!(groups.collect::<Vec<_>>(), expected);

    // The profile also needs to know it, and the two can have the same file.
    let package = opening.package();
    assert_eq!(package.manifest().format_version, 6);
    let mut options = package.manifest().variants[0].optional_groups.clone();
    options.sort_by(|a, b| b.name.cmp(&a.name));
    let groups = options
        .iter()
        .map(|it| (&*it.name, it.only_one_of.as_deref()));
    assert_eq!(groups.collect::<Vec<_>>(), expected);

    let package = opening.import_parts(&["In French"]).unwrap();
    let options = &package.manifest().variants[0].optional_groups;
    assert_eq!(options.len(), 1);
    assert_eq!(options[0].name, "In French");
}

#[test]
fn a_group_without_sense_is_rejected() {
    for download in [
        "[{file: a.pak, group: Opening}]",
        "[{file: a.pak, option: A, group: ' '}]",
        "[{file: a.pak, option: A, group: Opening}, {file: b.pak, option: A}]",
        "[{file: a.pak, option: A, group: Opening}, {file: b.pak, option: A, group: Ending}]",
    ] {
        let recipe = format!("title: Voices\ngame: kh3\ndownload: {download}\n");
        let voices = Mod::new(&recipe)
            .publish("a.pak", b"a")
            .publish("b.pak", b"b");
        assert!(
            matches!(voices.review(), Err(ImportError::Manifest(_))),
            "{download}"
        );
    }
}

#[test]
fn an_option_of_a_release_can_replace_a_file_of_the_mod() {
    // Create mods writes them like this.
    let recipe = "title: HD\ngame: kh2\ndownload:\n- file: hd.zip\n- file: hd-blue.zip\n  option: Blue\n  group: Colour\n- file: hd-red.zip\n  option: Red\n  group: Colour\nassets:\n- name: obj/a.bin\n  method: copy\n  source:\n  - name: obj/a.bin\n- name: obj/a.bin\n  method: copy\n  source:\n  - name: options/Blue/obj/a.bin\n- name: obj/a.bin\n  method: copy\n  source:\n  - name: options/Red/obj/a.bin\n";
    let hd = Mod::new(recipe)
        .publish("hd.zip", &zip(&[("obj/a.bin", b"always")]))
        .publish("hd-blue.zip", &zip(&[("options/Blue/obj/a.bin", b"blue")]))
        .publish("hd-red.zip", &zip(&[("options/Red/obj/a.bin", b"red")]));
    let options = hd.review().unwrap().options;
    let groups = options.iter().map(|it| (&*it.name, it.group.as_deref()));
    let expected = [("Blue", Some("Colour")), ("Red", Some("Colour"))];
    assert_eq!(groups.collect::<Vec<_>>(), expected);

    let file = || vec!["obj/a.bin".to_owned()];
    let package = hd.import_parts(&["Red"]).unwrap();
    assert_eq!(places(&package), (file(), vec![("Red".to_owned(), file())]));
    let package = hd.import_parts(&[]).unwrap();
    assert_eq!(places(&package), (file(), Vec::new()));
}

/// The first Kingdom Hearts keeps its changes in the repository and its videos in a release.
fn dubbed_videos(download: &str) -> Mod {
    let recipe = format!(
        "title: Dub\ngame: kh1\ndownload:\n{download}assets:\n- name: small.bin\n  method: copy\n  source:\n  - name: small.bin\n"
    );
    let videos = |song: &[u8]| {
        zip(&[
            ("KH1Movie/OPN.mp4", song),
            ("KH1Movie/LOP.mp4", b"scenes"),
            ("readme.txt", b"thanks"),
        ])
    };
    Mod::new(&recipe)
        .publish("videos-es.zip", &videos(b"spanish"))
        .publish("videos-en.zip", &videos(b"english"))
}

#[test]
fn the_videos_of_a_release_need_no_list() {
    let always = dubbed_videos("- videos-es.zip\n");
    let (files, options) = places(&always.package());
    assert_eq!(files, ["small.bin", "KH1Movie/LOP.mp4", "KH1Movie/OPN.mp4"]);
    assert!(options.is_empty());

    let songs = "- {file: videos-es.zip, option: In Spanish, group: Songs}\n- {file: videos-en.zip, option: In English, group: Songs}\n";
    let songs = dubbed_videos(songs);
    let small = || vec!["small.bin".to_owned()];
    assert_eq!(
        places(&songs.import_parts(&[]).unwrap()),
        (small(), Vec::new())
    );
    let package = songs.import_parts(&["In English"]).unwrap();
    let videos = vec!["KH1Movie/LOP.mp4".into(), "KH1Movie/OPN.mp4".into()];
    assert_eq!(
        places(&package),
        (small(), vec![("In English".to_owned(), videos)])
    );
}

#[test]
fn a_mod_can_be_only_videos() {
    let recipe = "title: Videos\ngame: kh2\ndownload: videos.zip\n";
    let mod_with = |name: &str| Mod::new(recipe).publish("videos.zip", &zip(&[(name, b"video")]));
    let video = "STEAM/juefigs/KH2ReSource/zmovie/en/opn.mp4";
    let (files, _) = places(&mod_with(video).package());
    assert_eq!(files, ["KH2ReSource/zmovie/en/opn.mp4"]);
    // Nobody knows where the other files go.
    assert!(matches!(
        mod_with("obj/a.mdlx").import(&[], &|_, _, _| ()),
        Err(ImportError::DownloadNeedsAssets)
    ));
}

#[test]
fn a_list_of_changes_can_say_which_video_changes() {
    let recipe = "title: Videos\ngame: kh1\ndownload: videos.zip\nassets:\n- name: STEAM/dt/KH1Movie/OPN.mp4\n  method: copy\n  source:\n  - name: new.mp4\n";
    let files = zip(&[("new.mp4", b"new"), ("KH1Movie/OPN.mp4", b"other")]);
    let package = Mod::new(recipe).publish("videos.zip", &files).package();
    assert_eq!(places(&package).0, ["KH1Movie/OPN.mp4"]);
    let operation = &package.manifest().variants[0].operations[0];
    let PatchAction::Replace(content) = operation.action(&package.manifest().id) else {
        panic!("a video replaces the one of the game");
    };
    let digest = format!("{:x}", Sha256::digest(b"new"));
    assert_eq!(content.digest.to_hex(), digest);
}

#[test]
fn several_files_can_be_the_same_part() {
    let recipe = "title: Songs\ngame: kh0.2\ndownload:\n- voices.zip\n- {file: opening.zip, option: Songs}\n- {file: ending.zip, option: Songs}\n";
    let videos = |name: &str| zip(&[(&format!("CriMovie/main/{name}.usm"), name.as_bytes())]);
    let songs = Mod::new(recipe)
        .publish("voices.zip", &videos("voices"))
        .publish("opening.zip", &videos("opening"))
        .publish("ending.zip", &videos("ending"));
    let review = songs.review().unwrap();
    let parts: Vec<_> = review.options.iter().map(|it| it.name.as_str()).collect();
    assert_eq!(parts, ["Songs"]);
    let package = songs.import_parts(&["Songs"]).unwrap();
    let options = &package.manifest().variants[0].optional_groups;
    assert_eq!(options.len(), 1);
    assert_eq!(options[0].operations.len(), 2);
    let package = songs.import_parts(&[]).unwrap();
    assert!(package.manifest().variants[0].optional_groups.is_empty());
}
