//! The mods that Panacea loads, without changing the files of the game.

use moogle_adapter_pc::{KH1_GAME, lua_backend};
use moogle_transaction::{FileInstaller, InstallControl};
use std::fs;
use std::path::{Path, PathBuf};

use super::external_code::play_with_approvals;
use super::fixture::{Fixture, pe_dll};
use crate::play::apply::{Preparation, Request};
use crate::play::approved_code::{ApprovedCode, ReviewedMod};
use crate::play::jobs::Job;
use crate::play::restore::{restore_originals, restore_originals_for_job};
use crate::play::status::status;

#[test]
fn existing_panacea_pipeline_skips_download_and_preserves_runtime_binaries() {
    let mut f = Fixture::new();
    f.add("voice.mod", "remastered/room0.ard/voice.bin", "");
    f.add("script.mod", "scripts/runtime.lua", "");
    let panacea = pe_dll(0x31);
    let backend = pe_dll(0x62);
    let settings = b"mod_path=C:\\mods\n\nenable_cache=True\n";
    let original_config = b"previous LuaBackend configuration";
    fs::write(f.root.join(lua_backend::PANACEA_RUNTIME), &panacea).unwrap();
    fs::write(f.root.join("LuaBackend.dll"), &backend).unwrap();
    fs::write(f.root.join("panacea_settings.txt"), settings).unwrap();
    fs::write(f.root.join("LuaBackend.toml"), original_config).unwrap();

    let Preparation::LuaConsent {
        key,
        existing_runtime,
        replacement_files,
        ..
    } = Request {
        prefer_direct_overlays: true,
        ..f.request()
    }
    .apply(&mut || panic!("review must not write"))
    .unwrap()
    else {
        panic!("existing runtime review missing")
    };
    assert!(existing_runtime);
    assert_eq!(
        replacement_files,
        ["LuaBackend.toml", "panacea_settings.txt"]
    );

    assert!(matches!(
        Request {
            prefer_direct_overlays: true,
            consent: Some(&key),
            ..f.request()
        }
        .apply(&mut || Ok(()))
        .unwrap(),
        Preparation::Ready
    ));
    assert_eq!(
        fs::read(f.root.join(lua_backend::PANACEA_RUNTIME)).unwrap(),
        panacea
    );
    assert_eq!(fs::read(f.root.join("LuaBackend.dll")).unwrap(), backend);
    assert_ne!(
        fs::read(f.root.join("panacea_settings.txt")).unwrap(),
        settings
    );
    assert_ne!(
        fs::read(f.root.join("LuaBackend.toml")).unwrap(),
        original_config
    );
    f.original();
    let installed = status(&f.root).unwrap();
    assert_eq!(installed.transactions.len(), 1);
    assert!(
        installed.transactions[0]
            .files
            .iter()
            .all(|path| !path.replace('\\', "/").starts_with("Image/dt/"))
    );
    let cached_selection = only_prepared_folder(&f);
    let cached_overlay = cached_selection.join("content/kh1/remastered/room0.ard/voice.bin");
    assert_eq!(fs::read(&cached_overlay).unwrap(), b"synthetic replacement");
    assert!(
        !f.root
            .join(".moogle-panacea/kh1/remastered/room0.ard/voice.bin")
            .exists()
    );
    assert!(matches!(
        Request {
            prefer_direct_overlays: true,
            consent: Some(&key),
            ..f.request()
        }
        .apply(&mut || Ok(()))
        .unwrap(),
        Preparation::Ready
    ));
    fs::remove_dir_all(&cached_selection).unwrap();
    assert!(matches!(
        Request {
            prefer_direct_overlays: true,
            consent: Some(&key),
            ..f.request()
        }
        .apply(&mut || Ok(()))
        .unwrap(),
        Preparation::Ready
    ));
    assert_eq!(fs::read(&cached_overlay).unwrap(), b"synthetic replacement");

    // An antivirus, a DLL that nobody accepted or a stray link must not leave the
    // profile unplayable: each damaged cache is rebuilt from its packages.
    let mut changed_cache = fs::read(&cached_overlay).unwrap();
    changed_cache[0] ^= 0xff;
    let outside = f.root.parent().unwrap().join("outside-cache");
    fs::create_dir(&outside).unwrap();
    fs::write(outside.join("keep.txt"), b"unrelated user file").unwrap();
    let extra = cached_selection.join("content/kh1/dll/other.dll");
    let link = cached_selection.join("content/kh1/link");
    let damages: [&dyn Fn(); 5] = [
        &|| fs::write(&cached_overlay, &changed_cache).unwrap(),
        &|| fs::remove_file(&cached_overlay).unwrap(),
        &|| fs::remove_dir_all(cached_selection.join("content")).unwrap(),
        &|| {
            fs::create_dir_all(extra.parent().unwrap()).unwrap();
            fs::write(&extra, b"another plugin").unwrap();
        },
        &|| link_directory(&outside, &link),
    ];
    for (index, damage) in damages.iter().enumerate() {
        damage();
        let result = Request {
            prefer_direct_overlays: true,
            consent: Some(&key),
            ..f.request()
        }
        .apply(&mut || Ok(()));
        assert!(
            matches!(result, Ok(Preparation::Ready)),
            "damage {index}: {result:?}"
        );
        assert_eq!(fs::read(&cached_overlay).unwrap(), b"synthetic replacement");
        assert!(!extra.exists());
        assert!(fs::symlink_metadata(&link).is_err());
    }
    assert_eq!(
        fs::read(outside.join("keep.txt")).unwrap(),
        b"unrelated user file"
    );
    assert_eq!(
        fs::read_dir(cached_selection.parent().unwrap())
            .unwrap()
            .count(),
        1,
        "discarded caches must not accumulate"
    );
    restore_originals(&f.root, &mut |_| InstallControl::Continue).unwrap();
    assert_eq!(
        fs::read(f.root.join(lua_backend::PANACEA_RUNTIME)).unwrap(),
        panacea
    );
    assert_eq!(fs::read(f.root.join("LuaBackend.dll")).unwrap(), backend);
    assert_eq!(
        fs::read(f.root.join("panacea_settings.txt")).unwrap(),
        settings
    );
    assert_eq!(
        fs::read(f.root.join("LuaBackend.toml")).unwrap(),
        original_config
    );
    assert!(
        !f.root
            .join(".moogle-panacea/kh1/remastered/room0.ard/voice.bin")
            .exists()
    );
    assert_eq!(fs::read(cached_overlay).unwrap(), b"synthetic replacement");
    assert!(!f.root.join(lua_backend::SCRIPT_DIR).exists());
}

/// The folder with the prepared files of the only profile played so far.
fn only_prepared_folder(f: &Fixture) -> PathBuf {
    let folders = fs::read_dir(&f.prepared.current)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect::<Vec<_>>();
    let [folder] = folders.as_slice() else {
        panic!("expected one prepared profile: {folders:?}")
    };
    folder.clone()
}

/// Plays the profile and accepts its review, as a person would.
fn play_and_authorize(f: &Fixture) {
    play_with_approvals(f, None);
}

#[test]
fn another_mod_manager_can_rewrite_the_settings_between_games() {
    let mut f = Fixture::new();
    f.add("voice.mod", "remastered/room0.ard/voice.bin", "");
    f.add("script.mod", "scripts/runtime.lua", "");
    let panacea = pe_dll(0x31);
    fs::write(f.root.join(lua_backend::PANACEA_RUNTIME), &panacea).unwrap();
    fs::write(f.root.join("LuaBackend.dll"), pe_dll(0x62)).unwrap();
    let write_settings = |manager: &str| {
        fs::write(
            f.root.join("panacea_settings.txt"),
            format!("mod_path=C:\\{manager}\nshow_console=False\n"),
        )
        .unwrap();
        fs::write(f.root.join("LuaBackend.toml"), format!("# {manager}\n")).unwrap();
    };
    let settings_of = |manager: &str| {
        fs::read_to_string(f.root.join("panacea_settings.txt")).unwrap()
            == format!("mod_path=C:\\{manager}\nshow_console=False\n")
            && fs::read_to_string(f.root.join("LuaBackend.toml")).unwrap()
                == format!("# {manager}\n")
    };
    write_settings("before");
    play_and_authorize(&f);
    assert!(!settings_of("before"));

    // Another manager starts a game: both files now belong to it. The same
    // profile must still be playable, without preparing its files again.
    for manager in ["other", "other-again"] {
        write_settings(manager);
        play_and_authorize(&f);
        let folder = only_prepared_folder(&f);
        assert!(
            fs::read_to_string(f.root.join("panacea_settings.txt"))
                .unwrap()
                .contains(folder.file_name().unwrap().to_str().unwrap())
        );
    }
    // Playing without mods gives the other manager its own files back.
    f.play(None, f.game, &mut || Ok(())).unwrap();
    assert!(settings_of("other-again"));

    // The same holds for "Restore originals" and for a rewrite while installed.
    play_and_authorize(&f);
    write_settings("last");
    restore_originals_for_job(&f.root, &Job::new("restore".into(), true)).unwrap();
    assert!(settings_of("last"));
    assert_eq!(
        fs::read(f.root.join(lua_backend::PANACEA_RUNTIME)).unwrap(),
        panacea
    );
    assert!(!f.root.join(lua_backend::SCRIPT_DIR).exists());
    assert!(status(&f.root).unwrap().transactions.is_empty());
    f.original();
}

#[test]
fn native_plugin_pipeline_requires_consent_and_restores_panacea_configuration() {
    let mut f = Fixture::new();
    f.add("plugin.mod", "dlls/example.dll", "");
    let panacea = pe_dll(0x31);
    let settings = b"mod_path=C:\\user-mods\r\n\r\nenable_cache=True\r\n";
    fs::write(f.root.join(lua_backend::PANACEA_RUNTIME), &panacea).unwrap();
    fs::write(f.root.join("panacea_settings.txt"), settings).unwrap();

    let Preparation::LuaConsent {
        key,
        mods,
        existing_runtime,
        replacement_files,
        ..
    } = f
        .request()
        .apply(&mut || panic!("consent review must not write"))
        .unwrap()
    else {
        panic!("native plugin review missing")
    };
    assert_eq!(
        mods,
        [ReviewedMod {
            name: "plugin.mod".into(),
            changed: false,
            files: vec!["dlls/example.dll".into()]
        }]
    );
    assert!(existing_runtime);
    assert_eq!(replacement_files, ["panacea_settings.txt"]);
    assert!(FileInstaller::open_existing(&f.root).unwrap().is_none());
    assert_eq!(
        fs::read(f.root.join("panacea_settings.txt")).unwrap(),
        settings
    );

    assert!(matches!(
        Request {
            consent: Some(&key),
            ..f.request()
        }
        .apply(&mut || Ok(()))
        .unwrap(),
        Preparation::Ready
    ));
    let plugin = f.root.join(".moogle-panacea/kh1/dll/example.dll");
    assert!(plugin.is_file());
    assert_eq!(
        fs::read(f.root.join(lua_backend::PANACEA_RUNTIME)).unwrap(),
        panacea
    );
    assert!(
        fs::read_to_string(f.root.join("panacea_settings.txt"))
            .unwrap()
            .contains(".moogle-panacea")
    );
    assert!(!f.root.join("LuaBackend.dll").exists());
    assert!(!f.root.join("LuaBackend.toml").exists());

    restore_originals(&f.root, &mut |_| InstallControl::Continue).unwrap();
    assert_eq!(
        fs::read(f.root.join("panacea_settings.txt")).unwrap(),
        settings
    );
    assert_eq!(
        fs::read(f.root.join(lua_backend::PANACEA_RUNTIME)).unwrap(),
        panacea
    );
    assert!(!plugin.exists());
}

#[test]
fn a_plugin_has_its_data_and_keeps_what_it_writes() {
    let mut f = Fixture::new_kh2();
    fs::write(f.root.join(lua_backend::PANACEA_RUNTIME), pe_dll(0x31)).unwrap();
    fs::write(f.root.join("panacea_settings.txt"), b"mod_path=C:\\mods\n").unwrap();
    f.add("plugin.mod", "dll/example.dll", "");
    f.add("data.mod", "dll/tweaks/command_menu_offsets.bin", "");
    f.add_file("settings.mod", "dll/example.ini", "", b"lights=on");
    let Preparation::LuaConsent { mods, .. } = f
        .request()
        .apply(&mut || panic!("a review must not write"))
        .unwrap()
    else {
        panic!("the plugin needs a review")
    };
    let files = mods.iter().flat_map(|item| &item.files).collect::<Vec<_>>();
    assert_eq!(files, ["dll/example.dll", "dll/example.ini"]);

    let store = ApprovedCode::new(f.temp.path().join("approved-code.json"));
    assert!(play_with_approvals(&f, Some(&store)).is_some());
    let plugins = only_prepared_folder(&f).join("content/kh2/dll");
    assert_eq!(
        fs::read(plugins.join("tweaks/command_menu_offsets.bin")).unwrap(),
        b"synthetic replacement"
    );

    fs::write(plugins.join("example.ini"), b"lights=off").unwrap();
    fs::write(plugins.join("example.log"), b"opened").unwrap();
    assert_eq!(play_with_approvals(&f, Some(&store)), None);
    assert_eq!(
        fs::read(plugins.join("example.ini")).unwrap(),
        b"lights=off"
    );
    assert!(plugins.join("example.log").is_file());
    f.play(None, f.game, &mut || Ok(())).unwrap();
    f.original();
}

#[test]
fn a_file_that_the_game_cannot_use_says_which_mod_has_it() {
    let mut f = Fixture::new_kh2();
    f.add("good.mod", "remastered/room0.ard/voice.bin", "");
    f.add("bad.mod", "dll/setup.exe", "");
    let error = f.apply().unwrap_err();
    let expected = "the mod 'bad.mod' has a file that this game cannot use: dll/setup.exe";
    assert_eq!(error, expected);

    f.enable("bad.mod", false);
    f.add_copy("old.mod", "room0.ard", "missing.ard");
    let error = f.apply().unwrap_err();
    let expected = "the mod 'old.mod' has a file that this game cannot use: missing.ard";
    assert_eq!(error, expected);
    f.original();
}

#[test]
fn data_overlay_pipeline_requests_missing_panacea_and_restores_existing_configuration() {
    let mut fixture = Fixture::new();
    fixture.add("overlay.mod", "new/virtual/asset.bin", "");
    let Preparation::LuaConsent {
        install_panacea,
        panacea_version,
        mods,
        replacement_files,
        ..
    } = fixture
        .request()
        .apply(&mut || panic!("consent review must not write"))
        .unwrap()
    else {
        panic!("missing Panacea review was not returned")
    };
    assert!(install_panacea);
    assert_eq!(
        panacea_version.as_deref(),
        Some(moogle_external_tools::panacea::VERSION)
    );
    assert!(mods.is_empty());
    assert!(replacement_files.is_empty());
    assert!(
        FileInstaller::open_existing(&fixture.root)
            .unwrap()
            .is_none()
    );
    fixture.original();

    let panacea = pe_dll(0x31);
    let settings = b"mod_path=C:\\user-mods\n\nenable_cache=True\n";
    fs::write(fixture.root.join(lua_backend::PANACEA_RUNTIME), &panacea).unwrap();
    fs::write(fixture.root.join("panacea_settings.txt"), settings).unwrap();

    fixture.apply().unwrap();
    let overlay = fixture
        .root
        .join(".moogle-panacea/kh1/new/virtual/asset.bin");
    assert_eq!(
        fs::read(&overlay).unwrap(),
        b"synthetic replacement".as_slice()
    );
    assert_eq!(
        fs::read(fixture.root.join(lua_backend::PANACEA_RUNTIME)).unwrap(),
        panacea
    );
    assert!(
        fs::read_to_string(fixture.root.join("panacea_settings.txt"))
            .unwrap()
            .contains(".moogle-panacea")
    );

    // Reusing and then disabling a profile must accept every path the adapter
    // placed in its own committed journal.
    fixture
        .play(Some(fixture.profile), KH1_GAME, &mut || Ok(()))
        .unwrap();
    fixture.play(None, KH1_GAME, &mut || Ok(())).unwrap();
    assert!(!overlay.exists());
    assert_eq!(
        fs::read(fixture.root.join("panacea_settings.txt")).unwrap(),
        settings
    );
    assert_eq!(
        fs::read(fixture.root.join(lua_backend::PANACEA_RUNTIME)).unwrap(),
        panacea
    );
    fixture.original();
}

fn link_directory(target: &Path, link: &Path) {
    #[cfg(unix)]
    std::os::unix::fs::symlink(target, link).unwrap();
    #[cfg(windows)]
    {
        // mklink reads a forward slash as the start of an option.
        let native = |path: &Path| path.components().collect::<PathBuf>();
        let output = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(native(link))
            .arg(native(target))
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}
