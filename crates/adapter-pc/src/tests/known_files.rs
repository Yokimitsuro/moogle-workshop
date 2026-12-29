use moogle_domain::{AssetTarget, VirtualPath};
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
    for (name, bytes) in [
        ("same", &original),
        ("changed", &changed),
        ("longer", &longer),
    ] {
        fs::write(folder.join(name), bytes).unwrap();
    }
    let paths = ["same", "changed", "longer", "missing"].map(|name| folder.join(name));
    let mut files: Vec<_> = paths
        .iter()
        .map(|path| ("room1.ard", path.as_path()))
        .collect();
    files.push(("new.ard", &paths[0]));
    files.push(("remastered/room1.ard/voice.bin", &paths[0]));
    let known = adapter.known_files();
    let same = known.compare(&files, &mut |_| true).unwrap();
    assert_eq!(same, [true, false, false, false, false, false]);
    assert!(known.compare(&files, &mut |_| false).is_err());
}
