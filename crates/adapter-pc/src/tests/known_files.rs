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
