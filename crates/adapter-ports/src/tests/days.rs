use moogle_domain::InstallationId;
use std::fs;
use std::path::PathBuf;
use tempfile::TempDir;

use super::{Content, File, plan, read, snapshot, write};
use crate::{Choices, DaysMods, Error, Listed, OwnMod, read_plan};

const CLOUD: &str = "mods/Cloud (Moogle 00C1)";
const PACK: &str = "mods/Pack (Moogle 00B2)";
const WAITING: &str = ".moogle-workshop-mods";
const ORDER: &str = "saves/mods/order.ini";

struct Game {
    _temp: TempDir,
    root: PathBuf,
}

impl Game {
    /// It already has a mod of the player.
    fn new() -> Self {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("game");
        write(&root, "mods/Mine/files/ui/a.bin", b"mine");
        write(&root, "saves/save.sav", b"save");
        write(&root, ORDER, b"Mine = on\nOther = off\n");
        Self { _temp: temp, root }
    }

    fn mods(&self) -> DaysMods {
        DaysMods::at(&self.root).unwrap()
    }

    /// Installs a profile. Returns how many files had to be written.
    fn play(&self, files: &[(&str, String, &[u8])]) -> Result<usize, Error> {
        self.play_with(files, &[])
    }

    /// The same, with choices for the mods of the player.
    fn play_with(
        &self,
        files: &[(&str, String, &[u8])],
        choices: &[(&str, bool)],
    ) -> Result<usize, Error> {
        let content = self.prepare_and_install(files, &chosen(choices), &|_| true)?;
        Ok(content.reads())
    }

    fn prepare_and_install(
        &self,
        files: &[(&str, String, &[u8])],
        choices: &Choices,
        is_in_library: &dyn Fn(&str) -> bool,
    ) -> Result<Content, Error> {
        let files = files
            .iter()
            .map(|(id, path, bytes)| (*id, path.as_str(), *bytes))
            .collect::<Vec<File<'_>>>();
        let (plan, content) = plan(InstallationId::new(), &files);
        let mods = self.mods();
        let prepared = mods.prepare(read_plan(&plan)?, &content, &mut |_| true)?;
        mods.install(&prepared, choices, is_in_library)?;
        Ok(content)
    }

    fn exists(&self, path: &str) -> bool {
        self.root.join(path).exists()
    }
}

fn chosen(choices: &[(&str, bool)]) -> Choices {
    let enabled = choices.iter();
    let enabled = enabled.map(|(name, is_on)| ((*name).to_owned(), *is_on));
    Choices {
        enabled: enabled.collect(),
        order: Vec::new(),
    }
}

fn cloud() -> [(&'static str, String, &'static [u8]); 2] {
    [
        ("mod.cloud", format!("{CLOUD}/mod.ini"), b"id=cloud"),
        ("mod.cloud", format!("{CLOUD}/files/ui/a.bin"), b"cloud"),
    ]
}

fn pack() -> [(&'static str, String, &'static [u8]); 1] {
    [("mod.pack", format!("{PACK}/textures/b.png"), b"pack")]
}

#[test]
fn a_profile_only_changes_its_own_folders() {
    let game = Game::new();
    let before = snapshot(&game.root);
    // The pack has more priority, so it goes first in the game.
    let profile = [&cloud()[..], &pack()[..]].concat();
    assert_eq!(game.play(&profile).unwrap(), 3);
    assert_eq!(
        read(&game.root, &format!("{CLOUD}/files/ui/a.bin")),
        "cloud"
    );
    assert_eq!(read(&game.root, &format!("{PACK}/textures/b.png")), "pack");
    assert_eq!(
        read(&game.root, ORDER),
        "Pack (Moogle 00B2) = on\nCloud (Moogle 00C1) = on\nMine = on\nOther = off\n"
    );
    assert_eq!(read(&game.root, "mods/Mine/files/ui/a.bin"), "mine");

    game.mods().remove(&mut |_| true).unwrap();
    assert_eq!(snapshot(&game.root), before);
    assert!(!game.exists(WAITING) && !game.exists(CLOUD));
    // Doing it again does nothing.
    game.mods().remove(&mut |_| true).unwrap();
}

#[test]
fn changing_the_profile_only_moves_folders() {
    let game = Game::new();
    let both = [&cloud()[..], &pack()[..]].concat();
    game.play(&both).unwrap();
    assert_eq!(game.play(&both).unwrap(), 0);
    assert_eq!(game.play(&pack()).unwrap(), 0);
    assert!(!game.exists(CLOUD) && game.exists(PACK));
    assert_eq!(
        read(&game.root, ORDER),
        "Pack (Moogle 00B2) = on\nMine = on\nOther = off\n"
    );

    game.mods().set_aside(&Choices::default()).unwrap();
    assert!(!game.exists(CLOUD) && !game.exists(PACK));
    assert_eq!(read(&game.root, ORDER), "Mine = on\nOther = off\n");
    assert_eq!(game.mods().installed().unwrap().len(), 2);

    // Another order, without writing any file.
    let reversed = [&pack()[..], &cloud()[..]].concat();
    assert_eq!(game.play(&reversed).unwrap(), 0);
    assert!(read(&game.root, ORDER).starts_with("Cloud (Moogle 00C1) = on\nPack"));
}

#[test]
fn a_new_version_of_a_mod_replaces_all_its_files() {
    let game = Game::new();
    game.play(&cloud()).unwrap();
    let update = [(
        "mod.cloud",
        format!("{CLOUD}/files/ui/new.bin"),
        &b"two"[..],
    )];
    assert_eq!(game.play(&update).unwrap(), 1);
    assert!(!game.exists(&format!("{CLOUD}/mod.ini")));
    assert_eq!(
        read(&game.root, &format!("{CLOUD}/files/ui/new.bin")),
        "two"
    );
    assert_eq!(game.mods().installed().unwrap(), [CLOUD]);
}

#[test]
fn a_missing_file_comes_back() {
    let game = Game::new();
    game.play(&cloud()).unwrap();
    fs::remove_file(game.root.join(format!("{CLOUD}/files/ui/a.bin"))).unwrap();
    assert_eq!(game.play(&cloud()).unwrap(), 2);
    assert_eq!(
        read(&game.root, &format!("{CLOUD}/files/ui/a.bin")),
        "cloud"
    );
}

#[test]
fn the_work_of_the_player_is_never_deleted() {
    for (file, bytes) in [("files/ui/a.bin", "mines"), ("notes.txt", "my notes")] {
        let game = Game::new();
        game.play(&cloud()).unwrap();
        write(&game.root, &format!("{CLOUD}/{file}"), bytes.as_bytes());
        let before = snapshot(&game.root);
        let error = game.play(&cloud()).unwrap_err();
        assert!(
            matches!(&error, Error::Edited(name) if name == CLOUD),
            "{error}"
        );
        assert!(matches!(
            game.mods().remove(&mut |_| true),
            Err(Error::Edited(_))
        ));
        let mut after = snapshot(&game.root);
        after.remove(&format!("{WAITING}/lock"));
        let mut before = before;
        before.remove(&format!("{WAITING}/lock"));
        assert_eq!(after, before);

        // Without its profile it waits with those changes, also if the mod is deleted.
        game.prepare_and_install(&pack(), &Choices::default(), &|_| false)
            .unwrap();
        let waiting = CLOUD.replace("mods", WAITING);
        assert_eq!(read(&game.root, &format!("{waiting}/{file}")), bytes);
        let error = game.play(&cloud()).unwrap_err();
        assert!(matches!(error, Error::Edited(name) if name == waiting));
    }
}

#[test]
fn a_folder_with_our_name_but_without_our_list_is_not_ours() {
    let game = Game::new();
    write(&game.root, &format!("{CLOUD}/files/ui/a.bin"), b"cloud");
    assert!(matches!(game.play(&cloud()), Err(Error::Edited(_))));
    assert_eq!(
        read(&game.root, &format!("{CLOUD}/files/ui/a.bin")),
        "cloud"
    );
}

#[test]
fn a_failure_leaves_the_previous_profile() {
    let game = Game::new();
    game.play(&cloud()).unwrap();
    let before = snapshot(&game.root.join("mods"));
    // The game cannot say the order, so the profile would not work well.
    fs::remove_file(game.root.join(ORDER)).unwrap();
    fs::create_dir(game.root.join(ORDER)).unwrap();
    assert!(game.play(&pack()).is_err());
    assert_eq!(snapshot(&game.root.join("mods")), before);
    fs::remove_dir(game.root.join(ORDER)).unwrap();
    game.play(&pack()).unwrap();
    assert!(game.exists(PACK) && !game.exists(CLOUD));
}

#[test]
fn the_folders_of_deleted_and_renamed_mods_go_away() {
    let game = Game::new();
    game.play(&[&cloud()[..], &pack()[..]].concat()).unwrap();
    // The new version of the pack has another title.
    let renamed = [(
        "mod.pack",
        "mods/Pack 2 (Moogle 00B2)/textures/b.png".to_owned(),
        &b"pack"[..],
    )];
    game.prepare_and_install(&renamed, &Choices::default(), &|id| id == "mod.pack")
        .unwrap();
    assert_eq!(
        game.mods().installed().unwrap(),
        ["mods/Pack 2 (Moogle 00B2)"]
    );
}

#[test]
fn a_mod_cannot_write_outside_its_folder() {
    for path in [
        "mods/Mine/files/ui/a.bin",
        "saves/save.sav",
        "khdays-native.exe",
        "mods/Bad (Moogle 0001)",
        "mods/Bad (Moogle 0001)/run.exe",
        "mods/Bad (Moogle 0001)/scripts/run.dll",
        "mods/Bad (Moogle 0001)/moogle-workshop.txt",
        "mods/Bad (Moogle 0001)/files/con.txt",
        "mods/Bad (Moogle 0001)/files/a?.bin",
    ] {
        let (plan, _) = plan(InstallationId::new(), &[("mod.bad", path, b"bad")]);
        assert!(read_plan(&plan).is_err(), "{path}");
    }
    let shared = [
        ("mod.one", "mods/Bad (Moogle 0001)/files/a.bin", &b"1"[..]),
        ("mod.two", "mods/Bad (Moogle 0001)/files/b.bin", b"2"),
    ];
    assert!(read_plan(&plan(InstallationId::new(), &shared).0).is_err());
}

#[test]
fn an_option_can_change_a_file_of_its_mod() {
    let (plan, _) = plan(
        InstallationId::new(),
        &[
            ("mod.one", "mods/One (Moogle 0001)/files/ui/A.bin", b"1"),
            ("mod.one", "mods/One (Moogle 0001)/files/ui/a.bin", b"22"),
            ("mod.one", "mods/One (Moogle 0001)/native/x.dll", b"dll"),
        ],
    );
    let mods = read_plan(&plan).unwrap();
    assert_eq!(mods[0].files.len(), 2);
    assert_eq!(mods[0].files["files/ui/a.bin"].size, 2);
    let libraries = mods[0].libraries().map(|(path, _)| path);
    assert_eq!(libraries.collect::<Vec<_>>(), ["native/x.dll"]);
}

#[test]
fn a_cancellation_does_not_change_the_game() {
    let game = Game::new();
    let before = snapshot(&game.root);
    let files = cloud().map(|(id, path, bytes)| (id, path, bytes));
    let files = files
        .each_ref()
        .map(|(id, path, bytes)| (*id, path.as_str(), *bytes));
    let (plan, content) = plan(InstallationId::new(), &files);
    let mods = read_plan(&plan).unwrap();
    let result = game
        .mods()
        .prepare(mods, &content, &mut |event| event.phase != "preparing-mods");
    assert!(matches!(result.err(), Some(Error::Cancelled)));
    game.mods().remove(&mut |_| true).unwrap();
    assert_eq!(snapshot(&game.root), before);
}

#[test]
fn the_mods_of_the_player_are_listed_like_in_the_game() {
    let game = Game::new();
    write(
        &game.root,
        "mods/Cloud/mod.ini",
        b"name = Cloud (KH1)\nauthor = Me\ndescription = Strife",
    );
    write(&game.root, "mods/Playable.days", b"project");
    write(&game.root, "mods/.hidden/a.bin", b"");
    write(&game.root, "mods/.days/Playable.days/a.bin", b"");
    write(&game.root, "mods/Ignored/.ignore", b"");
    write(&game.root, "mods/notes.txt", b"");
    write(&game.root, "mods/Other/a.bin", b"");
    game.play(&cloud()).unwrap();
    let own = |folder: &str, name: &str, enabled| OwnMod {
        folder: folder.into(),
        name: name.into(),
        author: None,
        description: None,
        enabled,
    };
    let with_everything = OwnMod {
        author: Some("Me".into()),
        description: Some("Strife".into()),
        ..own("Cloud", "Cloud (KH1)", true)
    };
    assert_eq!(
        game.mods().own_mods().unwrap(),
        [
            own("Mine", "Mine", true),
            own("Other", "Other", false),
            with_everything,
            own("Playable.days", "Playable", true),
        ]
    );
}

#[test]
fn a_profile_can_turn_off_the_mods_of_the_player() {
    let game = Game::new();
    write(&game.root, "mods/Other/a.bin", b"other");
    write(&game.root, "mods/New/a.bin", b"new");
    let before = snapshot(&game.root);

    let choices = [("Mine", false), ("Other", true), ("New", false)];
    game.play_with(&cloud(), &choices).unwrap();
    let list = "Cloud (Moogle 00C1) = on\nMine = off\nOther = on\nNew = off\n";
    assert_eq!(read(&game.root, ORDER), list);
    // The choices are of the profile, not of the player.
    let enabled = |game: &Game| {
        let own = game.mods().own_mods().unwrap().into_iter();
        own.map(|one| one.enabled).collect::<Vec<_>>()
    };
    assert_eq!(enabled(&game), [true, false, true]);
    game.play_with(&cloud(), &choices).unwrap();
    assert_eq!(read(&game.root, ORDER), list);

    // Another profile, without our mods.
    game.mods().set_aside(&chosen(&[("Mine", false)])).unwrap();
    assert_eq!(
        read(&game.root, ORDER),
        "Mine = off\nOther = off\nNew = on\n"
    );
    assert_eq!(enabled(&game), [true, false, true]);
    assert!(game.mods().installed().unwrap().contains(&ORDER.to_owned()));

    // Without a profile, everything is as the player had it. The files never changed.
    game.mods().set_aside(&Choices::default()).unwrap();
    assert_eq!(
        read(&game.root, ORDER),
        "Mine = on\nOther = off\nNew = on\n"
    );
    game.mods().remove(&mut |_| true).unwrap();
    let mut after = snapshot(&game.root);
    after.insert(ORDER.into(), before[ORDER].clone());
    assert_eq!(after, before);
    assert!(!game.exists(WAITING));
}

/// The list of a profile: the mods with a dot are of the profile.
fn ordered(list: &[&str]) -> Choices {
    let order = list.iter().map(|name| match name.contains('.') {
        true => Listed::Profile((*name).to_owned()),
        false => Listed::Player((*name).to_owned()),
    });
    Choices {
        order: order.collect(),
        ..Choices::default()
    }
}

#[test]
fn a_profile_can_mix_its_mods_with_the_ones_of_the_player() {
    let game = Game::new();
    write(&game.root, "mods/Other/a.bin", b"other");
    write(&game.root, "mods/New/a.bin", b"new");
    let before = snapshot(&game.root);
    let both = [&cloud()[..], &pack()[..]].concat();
    let play = |list: &[&str]| {
        game.prepare_and_install(&both, &ordered(list), &|_| true)
            .unwrap();
        read(&game.root, ORDER)
    };
    // The new mod has no place, so it goes last, like in the game.
    let list = ["Other", "mod.pack", "Mine", "mod.cloud"];
    let written = "Other = off\nPack (Moogle 00B2) = on\nMine = on\nCloud (Moogle 00C1) = on\n";
    assert_eq!(play(&list), written);
    assert_eq!(play(&list), written);
    assert!(play(&["mod.pack", "mod.cloud", "New"]).starts_with("Pack"));
    // The player still sees the first order.
    let own = game.mods().own_mods().unwrap().into_iter();
    let own = own.map(|one| one.folder).collect::<Vec<_>>();
    assert_eq!(own, ["Mine", "Other", "New"]);
    assert!(game.mods().installed().unwrap().contains(&ORDER.to_owned()));

    // Without mods of the profile, and then without a profile.
    game.mods().set_aside(&ordered(&["Other", "Mine"])).unwrap();
    let without = "Other = off\nMine = on\nNew = on\n";
    assert_eq!(read(&game.root, ORDER), without);
    game.mods().set_aside(&Choices::default()).unwrap();
    let first = "Mine = on\nOther = off\nNew = on\n";
    assert_eq!(read(&game.root, ORDER), first);
    play(&list);
    game.mods().remove(&mut |_| true).unwrap();
    let mut after = snapshot(&game.root);
    assert_eq!(read(&game.root, ORDER), first);
    after.insert(ORDER.into(), before[ORDER].clone());
    assert_eq!(after, before);
}

#[test]
fn an_order_that_the_player_changes_in_the_game_counts() {
    let game = Game::new();
    game.prepare_and_install(&cloud(), &ordered(&["Other", "Mine"]), &|_| true)
        .unwrap();
    write(&game.root, ORDER, b"Third = on\nMine = on\nOther = off\n");
    game.mods().set_aside(&Choices::default()).unwrap();
    let list = "Third = on\nMine = on\nOther = off\n";
    assert_eq!(read(&game.root, ORDER), list);
    game.mods().remove(&mut |_| true).unwrap();
    assert!(!game.exists(WAITING));
}

#[test]
fn restoring_turns_the_mods_of_the_player_on_again() {
    let game = Game::new();
    game.play_with(&cloud(), &[("Mine", false)]).unwrap();
    // The player moved the folder away for a while.
    fs::rename(game.root.join("mods/Mine"), game.root.join("Mine")).unwrap();
    game.play_with(&cloud(), &[("Mine", false)]).unwrap();
    game.mods().remove(&mut |_| true).unwrap();
    assert_eq!(read(&game.root, ORDER), "Mine = on\nOther = off\n");
}

#[test]
fn what_the_player_changes_in_the_game_counts() {
    let game = Game::new();
    game.play_with(&[], &[("Mine", false)]).unwrap();
    write(&game.root, ORDER, b"Mine = on\nOther = off\n");
    game.mods().set_aside(&Choices::default()).unwrap();
    assert_eq!(read(&game.root, ORDER), "Mine = on\nOther = off\n");

    write(&game.root, ORDER, b"Mine = off\nOther = off\n");
    game.mods().set_aside(&Choices::default()).unwrap();
    assert_eq!(read(&game.root, ORDER), "Mine = off\nOther = off\n");
}
