use std::fs;
use std::path::Path;

use super::fixture::{Fixture, fixture_pair, packages, plaintext_pair_with_bar};
use crate::games::{DDD_GAME, KH1_GAME};
use crate::{Error, Extracted, edition_for_game, extraction_date, extraction_size};

const NAME: &str = "voice/event/al/al_001.vset";
const PART: &str = "remastered/voice/event/al/al_001.vset/voice.bin";

/// A game where the first two packages have the same file. The other three have files that are
/// not in the lists of names.
fn game() -> Fixture {
    let fixture = Fixture::new();
    for package in &packages(KH1_GAME)[..2] {
        write_package(&fixture, package, fixture_pair(NAME));
    }
    fixture
}

fn write_package(fixture: &Fixture, package: &str, (hed, pkg): (Vec<u8>, Vec<u8>)) {
    let folder = fixture.game.join("Image/dt");
    fs::write(folder.join(format!("{package}.hed")), hed).unwrap();
    fs::write(folder.join(format!("{package}.pkg")), pkg).unwrap();
}

fn extract(fixture: &Fixture, folder: &Path, with_remastered: bool) -> Extracted {
    let adapter = fixture.adapter();
    adapter
        .extract(folder, with_remastered, &mut |_| true)
        .unwrap()
}

#[test]
fn the_files_are_extracted_with_their_parts() {
    let fixture = game();
    let folder = fixture.temp.path().join("files");
    let extracted = extract(&fixture, &folder, true);
    assert_eq!(
        extracted,
        Extracted {
            files: 2,
            missing: 3
        }
    );
    let adapter = fixture.adapter();
    let known = adapter.known_files();
    for path in [NAME, PART] {
        let file = folder.join(path);
        assert_eq!(
            known.compare(&[(path, &file)], &mut |_| true).unwrap(),
            [true]
        );
        let modified = fs::metadata(file).unwrap().modified().unwrap();
        assert_eq!(modified, extraction_date(path));
    }
}

#[test]
fn the_parts_are_optional() {
    let fixture = game();
    let folder = fixture.temp.path().join("files");
    let extracted = extract(&fixture, &folder, false);
    assert_eq!(
        extracted,
        Extracted {
            files: 1,
            missing: 3
        }
    );
    assert!(!folder.join("remastered").exists());
}

#[test]
fn the_files_of_the_person_are_kept() {
    let fixture = game();
    let folder = fixture.temp.path().join("files");
    extract(&fixture, &folder, true);
    fs::write(folder.join(NAME), "edited").unwrap();
    fs::remove_file(folder.join(PART)).unwrap();
    let extracted = extract(&fixture, &folder, true);
    assert_eq!(extracted.files, 2);
    assert_eq!(fs::read(folder.join(NAME)).unwrap(), b"edited");
    assert!(folder.join(PART).is_file());
}

#[test]
fn cancelling_leaves_no_half_files() {
    let fixture = game();
    let folder = fixture.temp.path().join("files");
    let result = fixture.adapter().extract(&folder, true, &mut |_| false);
    assert!(matches!(result, Err(Error::Cancelled)));
    assert!(!folder.exists());
}

#[test]
fn a_file_that_cannot_be_read_does_not_stop_the_others() {
    let fixture = game();
    let (hed, mut pkg) = plaintext_pair_with_bar("voice/event/al/al_002.vset", b"contents");
    // A way to store files that does not exist.
    pkg[8..12].copy_from_slice(&(-9_i32).to_le_bytes());
    write_package(&fixture, packages(KH1_GAME)[2], (hed, pkg));
    let folder = fixture.temp.path().join("files");
    let extracted = extract(&fixture, &folder, true);
    assert_eq!(
        extracted,
        Extracted {
            files: 2,
            missing: 3
        }
    );
}

#[test]
fn each_name_has_its_own_date() {
    assert_eq!(extraction_date("obj/A.mdlx"), extraction_date("OBJ/a.mdlx"));
    assert_ne!(extraction_date("obj/A.mdlx"), extraction_date("obj/B.mdlx"));
}

#[test]
fn only_the_collections_can_be_extracted() {
    for game in [KH1_GAME, DDD_GAME] {
        assert!(edition_for_game(game).is_some());
        assert!(extraction_size(game).is_some());
    }
    assert!(extraction_size("kh3-remind").is_none());
}
