//! Mods whose files are already in a release.

use moogle_source_download::{Release, ReleaseError, ReleaseFile, Releases};
use std::io::{Cursor, Read, Write};
use std::ops::Range;
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

use super::*;
use crate::{ChosenFile, create_for_release, published_files};

const PAGE: &str = "https://github.com/Aqua/Voices";
const ZERO_TWO: &str = "kh-0.2-birth-by-sleep";

/// The files of a release. One without contents cannot be downloaded.
struct Published(Vec<(&'static str, Vec<u8>)>);

impl Releases for Published {
    fn last(&self, repository: &str) -> Result<Release, ReleaseError> {
        assert_eq!(repository, "Aqua/Voices");
        let files = self.0.iter().map(|(name, contents)| {
            let size = contents.len().max(1);
            format!(
                r#"{{"name":"{name}","size":{size},"browser_download_url":"{PAGE}/releases/download/v1/{name}"}}"#
            )
        });
        let files = files.collect::<Vec<_>>().join(",");
        let answer = format!(
            r#"{{"tag_name":"v1","html_url":"{PAGE}/releases/tag/v1","assets":[{files}]}}"#
        );
        Release::read(answer.as_bytes())
    }

    fn open(&self, file: &ReleaseFile, part: Range<u64>) -> Result<Box<dyn Read>, ReleaseError> {
        let (_, contents) = self.0.iter().find(|(name, _)| *name == file.name).unwrap();
        if contents.is_empty() {
            return Err(ReleaseError::Limit);
        }
        Ok(Box::new(Cursor::new(
            contents[part.start as usize..].to_vec(),
        )))
    }
}

fn zip(files: &[&str]) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for name in files {
        zip.start_file(*name, SimpleFileOptions::default()).unwrap();
        zip.write_all(name.as_bytes()).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

fn chosen(files: &[(&str, Option<&str>)]) -> Vec<ChosenFile> {
    let files = files.iter().map(|(name, option)| ChosenFile {
        name: (*name).to_owned(),
        option: option.map(str::to_owned),
    });
    files.collect()
}

#[test]
fn only_the_files_for_the_game_can_be_chosen() {
    let release = Published(vec![
        ("Voices.pak", b"pak".to_vec()),
        ("Song.zip", zip(&["CriMovie/OPA.usm"])),
        ("Manual.zip", zip(&["manual.pdf"])),
        ("Damaged.zip", b"this is not a zip".to_vec()),
        ("Installer.exe", b"exe".to_vec()),
        ("Voices.part1.rar", b"rar".to_vec()),
    ]);
    let stages = Cell::new(0);
    let found = published_files(&release, "Aqua/Voices", ZERO_TWO, &|stage, _, total| {
        stages.set(stages.get() + 1);
        stage == "connecting" && total == 6
    });
    let found = found.unwrap();
    assert_eq!(stages.get(), 6);
    assert_eq!(
        (found.repository.as_str(), found.version.as_str()),
        ("Aqua/Voices", "v1")
    );
    let names: Vec<_> = found.files.iter().map(|file| file.name.as_str()).collect();
    assert_eq!(names, ["Voices.pak", "Song.zip"]);
    assert_eq!(found.files[0].size, 3);
    assert_eq!(
        found.left_out,
        [
            "Manual.zip",
            "Damaged.zip",
            "Installer.exe",
            "Voices.part1.rar"
        ]
    );

    let melody = published_files(&release, "Aqua/Voices", MELODY, &|_, _, _| true).unwrap();
    assert!(melody.files.is_empty());
    // A mod of this game can have any file, but only inside a ZIP.
    let days = published_files(&release, "Aqua/Voices", DAYS_PORT, &|_, _, _| true).unwrap();
    assert!(days.files.iter().all(|file| file.name.ends_with(".zip")));
    let cancelled = published_files(&release, "Aqua/Voices", ZERO_TWO, &|_, _, _| false);
    assert!(matches!(cancelled, Err(Error::Cancelled)));
    let collection = published_files(&release, "Aqua/Voices", KH2, &|_, _, _| true);
    assert!(matches!(collection, Err(Error::UnknownGame)));
    for name in ["Aqua", "Aqua/Voices/issues", "Aqua/..", "Aqua/a b"] {
        let wrong = published_files(&release, name, ZERO_TWO, &|_, _, _| true);
        assert!(matches!(wrong, Err(Error::NeededMod(_))), "{name}");
    }
}

/// Without an answer, nobody knows whether the file is for the game.
#[test]
fn a_lost_connection_is_not_a_wrong_file() {
    let release = Published(vec![("Voices.zip", Vec::new())]);
    let found = published_files(&release, "Aqua/Voices", ZERO_TWO, &|_, _, _| true);
    let error = found.unwrap_err().to_string();
    assert_eq!(error, "GitHub download limit reached");
}

#[test]
fn the_recipe_says_which_files_are_optional() {
    let place = tempfile::tempdir().unwrap();
    let icon = place.path().join("picture.png");
    fs::write(&icon, png()).unwrap();
    let group = |option: &str| (option.to_owned(), " Opening song ".to_owned());
    let details = ModDetails {
        icon: Some(icon),
        groups: BTreeMap::from([group("In Spanish"), group("In French")]),
        needs: vec!["https://github.com/Aqua/Base".into()],
        ..details()
    };
    let files = chosen(&[
        ("Voices.pak", None),
        ("OpeningES.zip", Some(" In Spanish ")),
        ("OpeningFR.zip", Some("In French")),
        ("Ending-1.zip", Some("Ending song")),
        ("Ending-2.zip", Some("Ending song")),
    ]);
    let folder = create_for_release(ZERO_TWO, &details, &files, place.path()).unwrap();
    assert_eq!(folder, place.path().join("My mod"));
    assert!(folder.join("icon.png").is_file());
    let recipe = fs::read_to_string(folder.join("mod.yml")).unwrap();
    let expected = "\
title: My mod
originalAuthor: Ana
description: |-
  Two
  lines
game: kh0.2
logo: icon.png
dependencies:
- name: Aqua/Base
download:
- file: Voices.pak
- file: OpeningES.zip
  option: In Spanish
  group: Opening song
- file: OpeningFR.zip
  option: In French
  group: Opening song
- file: Ending-1.zip
  option: Ending song
- file: Ending-2.zip
  option: Ending song
";
    assert_eq!(recipe, expected);
    let again = create_for_release(ZERO_TWO, &details, &files, place.path());
    assert!(matches!(again, Err(Error::FolderExists)));
}

#[test]
fn nothing_is_left_when_the_recipe_cannot_be_made() {
    let place = tempfile::tempdir().unwrap();
    let make = |game, files: &[ChosenFile]| {
        create_for_release(game, &details(), files, place.path()).unwrap_err()
    };
    assert!(matches!(make(ZERO_TWO, &[]), Error::NoFiles));
    let files = chosen(&[("Voices.pak", None)]);
    assert!(matches!(make(KH2, &files), Error::UnknownGame));
    let nameless = chosen(&[("Voices.pak", Some(" "))]);
    assert!(matches!(make(ZERO_TWO, &nameless), Error::Place(_)));
    assert_eq!(fs::read_dir(place.path()).unwrap().count(), 0);
}
