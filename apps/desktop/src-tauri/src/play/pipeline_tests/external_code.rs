//! The scripts and plugins of the mods, which the player has to accept first.

use moogle_adapter_pc::lua_backend;
use moogle_transaction::{FileInstaller, InstallControl};
use std::fs;

use super::fixture::{Fixture, pe_dll};
use crate::play::apply::{Preparation, Request};
use crate::play::approved_code::ApprovedCode;
use crate::play::launch::prepare_for_play;
use crate::play::restore::restore_originals;

#[test]
fn unapproved_lua_never_partially_installs_the_compatible_mod() {
    let mut f = Fixture::new();
    f.add("voice.mod", "remastered/room0.ard/voice.bin", "");
    f.add("script.mod", "scripts/runtime.lua", "");
    assert!(f.apply().unwrap_err().contains("requires explicit consent"));
    f.original();
    assert!(FileInstaller::open_existing(&f.root).unwrap().is_none());
    assert_eq!(fs::read_dir(&f.stage).unwrap().count(), 0);
}

#[test]
fn lua_review_and_stale_consent_do_not_download_or_modify_the_game() {
    let mut f = Fixture::new();
    f.add("script.mod", "scripts/runtime.lua", "");
    let review = |f: &Fixture, consent: Option<&str>| {
        Request {
            consent,
            ..f.request()
        }
        .apply(&mut || panic!("review must not reach a write boundary"))
        .unwrap()
    };
    let shown = review(&f, None);
    // These are the names that ProfilePlay.tsx reads.
    let sent = serde_json::to_value(&shown).unwrap();
    let mut fields = sent.as_object().unwrap().keys().collect::<Vec<_>>();
    fields.sort();
    assert_eq!(
        fields,
        [
            "existingRuntime",
            "installPanacea",
            "key",
            "loaderChanged",
            "mods",
            "panaceaVersion",
            "replacementFiles",
            "status",
            "version"
        ]
    );
    assert_eq!(sent["status"], "luaConsent");
    assert_eq!(
        sent["mods"],
        serde_json::json!([{
            "name": "script.mod", "changed": false, "files": ["scripts/runtime.lua"]
        }])
    );
    let Preparation::LuaConsent { key: first, .. } = shown else {
        panic!("consent missing")
    };
    fs::write(f.root.join(lua_backend::LUA_RUNTIME), b"existing loader").unwrap();
    fs::write(f.root.join("LuaBackend.toml"), b"existing config").unwrap();
    let Preparation::LuaConsent {
        key: loader_key,
        replacement_files,
        ..
    } = review(&f, Some(&first))
    else {
        panic!("loader replacement requires new consent")
    };
    assert_ne!(first, loader_key);
    assert_eq!(
        replacement_files,
        [lua_backend::LUA_RUNTIME, "LuaBackend.toml"]
    );
    fs::write(
        f.root.join(lua_backend::LUA_RUNTIME),
        b"updated existing loader",
    )
    .unwrap();
    let Preparation::LuaConsent {
        key: changed_key, ..
    } = review(&f, Some(&loader_key))
    else {
        panic!("changed original requires new consent")
    };
    assert_ne!(loader_key, changed_key);
    assert_eq!(
        fs::read(f.root.join(lua_backend::LUA_RUNTIME)).unwrap(),
        b"updated existing loader"
    );
    assert_eq!(
        fs::read(f.root.join("LuaBackend.toml")).unwrap(),
        b"existing config"
    );
    f.add("another.mod", "scripts/another.lua", "");
    let Preparation::LuaConsent { key: second, .. } = review(&f, Some(&first)) else {
        panic!("stale consent accepted")
    };
    assert_ne!(first, second);
    f.original();
    assert!(FileInstaller::open_existing(&f.root).unwrap().is_none());
    assert_eq!(fs::read_dir(&f.stage).unwrap().count(), 0);
}

/// Like `play_and_authorize`. Returns the mods marked as changed, or nothing
/// when no review was necessary.
pub(super) fn play_with_approvals(
    f: &Fixture,
    approved: Option<&ApprovedCode>,
) -> Option<Vec<String>> {
    let mut consent = None;
    let mut reviewed = None;
    loop {
        let result = prepare_for_play(
            &Request {
                profile: Some(f.profile),
                prefer_direct_overlays: true,
                consent: consent.as_deref(),
                approved,
                ..f.request()
            },
            f.game,
            &mut || Ok(()),
        )
        .unwrap();
        match result {
            Preparation::Ready => return reviewed,
            Preparation::LuaConsent {
                key,
                mods,
                loader_changed,
                ..
            } => {
                assert!(consent.is_none(), "the review was already accepted");
                consent = Some(key);
                let mut changed = mods
                    .into_iter()
                    .filter(|item| item.changed)
                    .map(|item| item.name)
                    .collect::<Vec<_>>();
                if loader_changed {
                    changed.push("loader".into());
                }
                reviewed = Some(changed);
            }
        }
    }
}

#[test]
fn approved_code_is_reviewed_again_only_when_some_of_it_is_new() {
    let mut f = Fixture::new();
    f.add("script.mod", "scripts/first.lua", "");
    f.add("other.mod", "scripts/second.lua", "");
    f.enable("other.mod", false);
    fs::write(f.root.join(lua_backend::PANACEA_RUNTIME), pe_dll(0x31)).unwrap();
    fs::write(f.root.join("LuaBackend.dll"), pe_dll(0x62)).unwrap();
    let settings_path = f.root.join("panacea_settings.txt");
    let settings = |text: &str| {
        fs::write(&settings_path, format!("mod_path=C:\\{text}\n")).unwrap();
    };
    settings("before");
    let store = ApprovedCode::new(f.temp.path().join("approved-code.json"));
    let everything_is_new = Some(Vec::new());
    assert_eq!(play_with_approvals(&f, Some(&store)), everything_is_new);

    // Another manager rewrites the settings, or the player leaves and returns.
    settings("other");
    assert_eq!(play_with_approvals(&f, Some(&store)), None);
    restore_originals(&f.root, &mut |_| InstallControl::Continue).unwrap();
    assert_eq!(play_with_approvals(&f, Some(&store)), None);

    // Only the added script is new. Any mix of approved files needs no review.
    f.enable("other.mod", true);
    assert_eq!(
        play_with_approvals(&f, Some(&store)),
        Some(vec!["other.mod".to_owned()])
    );
    f.enable("script.mod", false);
    assert_eq!(play_with_approvals(&f, Some(&store)), None);

    // The same name with other contents is a different script.
    f.enable("other.mod", false);
    f.add_file(
        "update.mod",
        "scripts/first.lua",
        "",
        b"function _OnFrame() print(1) end",
    );
    assert_eq!(
        play_with_approvals(&f, Some(&store)),
        Some(vec!["update.mod".to_owned()])
    );

    // So is another version of the loader that runs them.
    fs::write(f.root.join("LuaBackend.dll"), pe_dll(0x63)).unwrap();
    assert_eq!(
        play_with_approvals(&f, Some(&store)),
        Some(vec!["loader".to_owned()])
    );
    // Without the memory, or once it is lost, every change is reviewed.
    settings("last");
    assert_eq!(play_with_approvals(&f, None), everything_is_new);
    settings("really-last");
    fs::write(f.temp.path().join("approved-code.json"), b"{}").unwrap();
    assert_eq!(play_with_approvals(&f, Some(&store)), everything_is_new);
}

#[test]
fn a_review_that_is_not_accepted_approves_nothing() {
    let mut f = Fixture::new();
    f.add("plugin.mod", "dlls/example.dll", "");
    fs::write(f.root.join(lua_backend::PANACEA_RUNTIME), pe_dll(0x31)).unwrap();
    fs::write(f.root.join("panacea_settings.txt"), b"mod_path=C:\\mods\n").unwrap();
    let store = ApprovedCode::new(f.temp.path().join("approved-code.json"));
    for key in [None, Some("another-review")] {
        let result = prepare_for_play(
            &Request {
                profile: Some(f.profile),
                prefer_direct_overlays: true,
                consent: key,
                approved: Some(&store),
                ..f.request()
            },
            f.game,
            &mut || panic!("a review must not write"),
        )
        .unwrap();
        assert!(matches!(result, Preparation::LuaConsent { .. }));
        assert!(!f.temp.path().join("approved-code.json").exists());
    }
    assert!(play_with_approvals(&f, Some(&store)).is_some());
    assert!(f.temp.path().join("approved-code.json").exists());
}

#[test]
fn a_script_is_reviewed_in_every_game_before_anything_is_written() {
    let games = [
        Fixture::new_kh2,
        Fixture::new_recom,
        Fixture::new_bbs,
        Fixture::new_ddd,
    ];
    for new in games {
        let mut f = new();
        f.add("script.mod", "scripts/runtime.lua", "");
        let result = f
            .request()
            .apply(&mut || panic!("consent review must not reach a write boundary"))
            .unwrap();
        let Preparation::LuaConsent { mods, .. } = result else {
            panic!("{} did not ask", f.game)
        };
        assert_eq!(mods.len(), 1);
        assert_eq!(mods[0].files.len(), 1);
        f.original();
        assert!(FileInstaller::open_existing(&f.root).unwrap().is_none());
        assert_eq!(fs::read_dir(&f.stage).unwrap().count(), 0);
    }
}
