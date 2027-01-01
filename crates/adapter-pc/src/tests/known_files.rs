use moogle_domain::{AssetTarget, VirtualPath};
use moogle_formats_pc_package::path_hash;
use std::fs;

use super::fixture::{Fixture, fixture_pair, packages};
use crate::games::KH1_GAME;

#[test]
fn files_are_found_with_any_capital_letters() {
    let fixture = Fixture::new();
    let (hed, pkg) = fixture_pair("obj/P_EX100.a.us");
    let folder = fixture.game.join("Image/dt");
    let package = packages(KH1_GAME)[0];
    fs::write(folder.join(format!("{package}.hed")), hed).unwrap();
    fs::write(folder.join(format!("{package}.pkg")), pkg).unwrap();
    let adapter = fixture.adapter();
    let files = adapter.known_files();
    for (path, found) in [
        ("room1.ard", Some("room1.ard")),
        ("ROOM1.ARD", Some("room1.ard")),
        ("obj/P_EX100.a.us", Some("obj/P_EX100.a.us")),
        ("OBJ/p_ex100.a.us", Some("obj/P_EX100.a.us")),
        (
            "remastered/obj/p_ex100.a.us/Voice.BIN",
            Some("remastered/obj/P_EX100.a.us/voice.bin"),
        ),
        ("remastered/room1.ard/music.bin", None),
        ("remastered/other.ard/voice.bin", None),
        ("new.ard", None),
    ] {
        assert_eq!(files.find(path).as_deref(), found, "{path}");
    }
}

#[test]
fn files_are_compared_with_the_ones_of_the_game() {
    let fixture = Fixture::new();
    let adapter = fixture.adapter();
    let original = AssetTarget::Path(VirtualPath::new("room1.ard").unwrap());
    let original = adapter
        .read_original_asset(&original, &mut |_| true)
        .unwrap();
    let folder = fixture.temp.path();
    let mut changed = original.clone();
    changed[0] ^= 1;
    let longer = [original.as_slice(), b"more"].concat();
    // Other programs leave the last block of the package complete.
    let mut padded = original.clone();
    padded.resize(original.len().next_multiple_of(16), 0);
    let mut other_padded = changed.clone();
    other_padded.resize(padded.len(), 0);
    let two_blocks = [padded.as_slice(), &[0; 16]].concat();
    for (name, bytes) in [
        ("same", &original),
        ("changed", &changed),
        ("longer", &longer),
        ("padded", &padded),
        ("other padded", &other_padded),
        ("two blocks", &two_blocks),
    ] {
        fs::write(folder.join(name), bytes).unwrap();
    }
    let names = [
        "same",
        "padded",
        "changed",
        "longer",
        "other padded",
        "two blocks",
        "missing",
    ];
    let paths = names.map(|name| folder.join(name));
    let mut files: Vec<_> = paths
        .iter()
        .map(|path| ("room1.ard", path.as_path()))
        .collect();
    files.push(("new.ard", &paths[0]));
    files.push(("remastered/room1.ard/voice.bin", &paths[0]));
    let known = adapter.known_files();
    let same = known.compare(&files, &mut |_| true).unwrap();
    assert_eq!(
        same,
        [true, true, false, false, false, false, false, false, false]
    );
    assert!(known.compare(&files, &mut |_| false).is_err());
}

#[test]
fn a_file_without_contents_in_the_game_is_not_a_change() {
    let fixture = Fixture::new();
    let folder = fixture.game.join("Image/dt");
    let package = packages(KH1_GAME)[0];
    let mut hed = vec![0; 32];
    hed[..16].copy_from_slice(&path_hash("Log.txt"));
    fs::write(folder.join(format!("{package}.hed")), hed).unwrap();
    let file = fixture.temp.path().join("Log.txt");
    fs::write(&file, b"bytes of another file").unwrap();
    let adapter = fixture.adapter();
    let known = adapter.known_files();
    let part = "remastered/Log.txt/sky.dds";
    assert_eq!(known.find(part).as_deref(), Some(part));
    let files = [("Log.txt", file.as_path()), (part, file.as_path())];
    let same = known.compare(&files, &mut |_| true);
    assert_eq!(same.unwrap(), [true, true]);
}

#[test]
fn the_videos_are_outside_the_packages() {
    let fixture = Fixture::new();
    let folder = fixture.game.join("STEAM/dt/KH1Movie");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("OPN.mp4"), b"opening").unwrap();
    let adapter = fixture.adapter();
    let known = adapter.known_files();
    assert_eq!(
        known.find("my mod/kh1movie/opn.mp4").as_deref(),
        Some("KH1Movie/OPN.mp4")
    );
    assert_eq!(known.find("KH1Movie/NEW.mp4"), None);

    let [same, changed] = [&b"opening"[..], b"another"].map(|contents| {
        let file = fixture.temp.path().join(format!("{}.mp4", contents[0]));
        fs::write(&file, contents).unwrap();
        file
    });
    let files = [
        ("KH1Movie/OPN.mp4", same.as_path()),
        ("KH1Movie/OPN.mp4", &changed),
        ("KH1Movie/NEW.mp4", &same),
    ];
    let same = known.compare(&files, &mut |_| true).unwrap();
    assert_eq!(same, [true, false, false]);
}
