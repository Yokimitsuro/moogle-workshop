//! Mods whose scripts load a DLL of `scripts/io_packages`.

use moogle_adapter_pc::lua_backend::{self, SCRIPT_DIR};
use moogle_transaction::InstallControl;
use std::fs;
use std::path::PathBuf;

use super::external_code::play_with_approvals;
use super::fixture::{Fixture, pe_dll};
use crate::play::apply::{Preparation, Request};
use crate::play::approved_code::ApprovedCode;
use crate::play::restore::restore_originals;

const TARGET: &str = "scripts/io_packages/Net.dll";

/// Panacea and LuaBackend are already in the game.
fn game_with_loader() -> Fixture {
    let mut f = Fixture::new_bbs();
    fs::write(f.root.join(lua_backend::PANACEA_RUNTIME), pe_dll(0x31)).unwrap();
    fs::write(f.root.join("LuaBackend.dll"), pe_dll(0x62)).unwrap();
    fs::write(f.root.join("panacea_settings.txt"), b"mod_path=C:\\mods\n").unwrap();
    f.add("start.mod", "scripts/start.lua", "");
    f.add("net.mod", TARGET, "");
    // The DLL looks for this file in the folder of the loose files.
    f.add("data.mod", "netdata/first.bin", "");
    f
}

fn modules(f: &Fixture) -> PathBuf {
    f.root.join(SCRIPT_DIR).join("io_packages")
}

#[test]
fn a_dll_of_a_script_is_reviewed_installed_and_removed() {
    let f = game_with_loader();
    let review = f
        .request()
        .apply(&mut || panic!("a review must not write"))
        .unwrap();
    let Preparation::LuaConsent { mods, .. } = review else {
        panic!("the DLL needs a review")
    };
    let files = mods.iter().flat_map(|item| &item.files).collect::<Vec<_>>();
    assert_eq!(files, ["scripts/start.lua", TARGET]);
    assert!(!f.root.join(SCRIPT_DIR).exists());

    let store = ApprovedCode::new(f.temp.path().join("approved-code.json"));
    assert_eq!(play_with_approvals(&f, Some(&store)), Some(Vec::new()));
    let installed = modules(&f).join("Net.dll");
    assert_eq!(fs::read(&installed).unwrap(), pe_dll(0x71));
    let settings = fs::read_to_string(f.root.join("panacea_settings.txt")).unwrap();
    let data = settings.trim().split_once("mod_path=").unwrap().1;
    let data = match data.strip_prefix("Z:") {
        Some(unix) if cfg!(unix) => PathBuf::from(unix.replace('\\', "/")),
        _ => PathBuf::from(data),
    };
    assert!(data.join("bbs/netdata/first.bin").is_file());

    // Playing again does not ask or write anything.
    let written = fs::metadata(&installed).unwrap().modified().unwrap();
    assert_eq!(play_with_approvals(&f, Some(&store)), None);
    assert_eq!(
        fs::metadata(&installed).unwrap().modified().unwrap(),
        written
    );
    restore_originals(&f.root, &mut |_| InstallControl::Continue).unwrap();
    assert!(!f.root.join(SCRIPT_DIR).exists());
    f.original();
}

#[test]
fn a_changed_dll_is_reviewed_again() {
    let mut f = game_with_loader();
    let store = ApprovedCode::new(f.temp.path().join("approved-code.json"));
    play_with_approvals(&f, Some(&store));
    f.enable("net.mod", false);
    f.add_file("update.mod", TARGET, "", &pe_dll(0x72));
    assert_eq!(
        play_with_approvals(&f, Some(&store)),
        Some(vec!["update.mod".to_owned()])
    );
    let installed = modules(&f).join("Net.dll");
    assert_eq!(fs::read(&installed).unwrap(), pe_dll(0x72));

    // Without the mod, its DLL goes away and the script stays.
    f.enable("update.mod", false);
    assert_eq!(play_with_approvals(&f, Some(&store)), None);
    assert!(!modules(&f).exists());
    assert!(f.root.join(SCRIPT_DIR).join("profile.lua").is_file());
}

#[test]
fn the_files_that_a_dll_saves_do_not_block_the_profile() {
    let mut f = game_with_loader();
    let store = ApprovedCode::new(f.temp.path().join("approved-code.json"));
    play_with_approvals(&f, Some(&store));
    let settings = modules(&f).join("net.json");
    fs::write(&settings, b"{}").unwrap();
    assert_eq!(play_with_approvals(&f, Some(&store)), None);
    f.enable("net.mod", false);
    assert_eq!(play_with_approvals(&f, Some(&store)), None);
    f.enable("net.mod", true);
    assert_eq!(play_with_approvals(&f, Some(&store)), None);
    assert!(modules(&f).join("Net.dll").is_file());

    restore_originals(&f.root, &mut |_| InstallControl::Continue).unwrap();
    assert!(!modules(&f).join("Net.dll").exists());
    assert_eq!(fs::read(settings).unwrap(), b"{}");
}

#[test]
fn a_file_that_is_not_a_dll_changes_nothing_even_when_it_is_accepted() {
    let mut f = game_with_loader();
    f.enable("net.mod", false);
    f.add_file("bad.mod", TARGET, "", b"this is only text");
    let Preparation::LuaConsent { key, .. } = f.request().apply(&mut || Ok(())).unwrap() else {
        panic!("the file needs a review")
    };
    let accepted = Request {
        consent: Some(&key),
        ..f.request()
    };
    let error = accepted.apply(&mut || panic!("nothing can be written"));
    assert!(error.unwrap_err().contains("not a valid PE file"));
    assert!(!f.root.join(SCRIPT_DIR).exists());
    f.original();
}
