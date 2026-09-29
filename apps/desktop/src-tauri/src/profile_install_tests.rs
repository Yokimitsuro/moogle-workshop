use super::*;

#[test]
fn interrupted_commit_blocks_launch_and_recovers_without_the_profile() {
    let mut f = Fixture::new();
    f.add("voice.mod", "remastered/room0.ard/voice.bin", "");
    let mut checks = 0;
    let stopped = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _ = apply(
            &f.library,
            f.profile,
            &f.root,
            "dt",
            &f.stage,
            &f.job,
            &mut || {
                checks += 1;
                if checks == 4 {
                    panic!("synthetic crash between pair replacements");
                }
                Ok(())
            },
        );
    }));
    assert!(stopped.is_err());
    assert!(ensure_launchable(&f.root).is_err());
    f.library = ModLibrary::default();
    restore_originals(&f.root, &mut |_| InstallControl::Continue).unwrap();
    ensure_launchable(&f.root).unwrap();
    f.original();
}
#[test]
fn game_start_during_commit_rolls_back_and_reports_non_cancellable_restore() {
    let mut f = Fixture::new();
    f.add("voice.mod", "remastered/room0.ard/voice.bin", "");
    let mut checks = 0;
    let error = apply(
        &f.library,
        f.profile,
        &f.root,
        "dt",
        &f.stage,
        &f.job,
        &mut || {
            checks += 1;
            if checks == 4 {
                Err("Game started".into())
            } else {
                Ok(())
            }
        },
    )
    .unwrap_err();
    assert!(error.contains("Game started"));
    assert!(!f.job.progress.lock().unwrap().cancellable);
    f.original();
    assert!(status(&f.root).unwrap().transactions.is_empty());
}

use moogle_domain::{Digest, EditionId, GameId};
use moogle_formats_pc_package::{Bundle, Index, path_hash};
use moogle_library::ModLibrary;
use sha2::Sha256;
use std::fs;
use std::io::Cursor;
use tempfile::TempDir;
use zip::write::SimpleFileOptions;

fn put(bytes: &mut [u8], at: usize, value: u32) {
    bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
}
fn pair(base: &str) -> (Vec<u8>, Vec<u8>) {
    let mut pkg = vec![0; 112];
    put(&mut pkg, 0, 4);
    put(&mut pkg, 4, 1);
    put(&mut pkg, 8, u32::MAX);
    pkg[16..25].copy_from_slice(b"voice.bin");
    put(&mut pkg, 48, 68);
    put(&mut pkg, 52, 23);
    put(&mut pkg, 56, 20);
    put(&mut pkg, 60, u32::MAX);
    pkg[64..80].fill(0xa1);
    pkg[80..].fill(0xb2);
    let mut hed = vec![0; 32];
    hed[..16].copy_from_slice(&path_hash(base));
    put(&mut hed, 24, 112);
    put(&mut hed, 28, 4);
    (hed, pkg)
}

fn bbs_arc_fixture() -> Vec<u8> {
    let payload = b"old";
    let mut bytes = Vec::with_capacity(64);
    bytes.extend_from_slice(b"ARC\0");
    bytes.extend_from_slice(&1_u16.to_le_bytes());
    bytes.extend_from_slice(&1_u16.to_le_bytes());
    bytes.extend_from_slice(&[0; 8]);
    bytes.extend_from_slice(&0_u32.to_le_bytes());
    bytes.extend_from_slice(&48_u32.to_le_bytes());
    bytes.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    bytes.extend_from_slice(&[0; 4]);
    let mut name = [0_u8; 16];
    name[..9].copy_from_slice(b"first.bin");
    bytes.extend_from_slice(&name);
    bytes.extend_from_slice(payload);
    bytes.resize(64, 0);
    bytes
}

fn pair_with_plaintext_base(base: &str, content: &[u8]) -> (Vec<u8>, Vec<u8>) {
    let padded = (content.len() + 15) & !15;
    let total = 64 + padded + 32;
    let mut pkg = vec![0; total];
    put(&mut pkg, 0, content.len() as u32);
    put(&mut pkg, 4, 1);
    put(&mut pkg, 8, u32::MAX - 1);
    pkg[16..25].copy_from_slice(b"voice.bin");
    put(&mut pkg, 48, (64 + content.len()) as u32);
    put(&mut pkg, 52, 23);
    put(&mut pkg, 56, 20);
    put(&mut pkg, 60, u32::MAX);
    pkg[64..64 + content.len()].copy_from_slice(content);
    pkg[64 + padded..].fill(0xb2);
    let mut hed = vec![0; 32];
    hed[..16].copy_from_slice(&path_hash(base));
    put(&mut hed, 24, total as u32);
    put(&mut hed, 28, content.len() as u32);
    (hed, pkg)
}
fn pe() -> Vec<u8> {
    let mut bytes = vec![0; 0x188];
    bytes[..2].copy_from_slice(b"MZ");
    put(&mut bytes, 0x3c, 0x80);
    bytes[0x80..0x84].copy_from_slice(b"PE\0\0");
    bytes[0x84..0x86].copy_from_slice(&0x8664u16.to_le_bytes());
    bytes[0x86..0x88].copy_from_slice(&1u16.to_le_bytes());
    bytes[0x94..0x96].copy_from_slice(&0xf0u16.to_le_bytes());
    bytes[0x96..0x98].copy_from_slice(&0x22u16.to_le_bytes());
    bytes[0x98..0x9a].copy_from_slice(&0x20bu16.to_le_bytes());
    bytes
}
fn pe_dll(marker: u8) -> Vec<u8> {
    let mut bytes = pe();
    bytes[0x96..0x98].copy_from_slice(&0x2022u16.to_le_bytes());
    bytes[0x100] = marker;
    bytes
}
struct Fixture {
    temp: TempDir,
    root: PathBuf,
    stage: PathBuf,
    library: ModLibrary,
    profile: ProfileId,
    job: Job,
    game: &'static str,
    first_package: String,
    original_first: (Vec<u8>, Vec<u8>),
}
impl Fixture {
    fn new() -> Self {
        Self::new_for(
            GAME,
            "KINGDOM HEARTS FINAL MIX.exe",
            &[
                "kh1_first",
                "kh1_second",
                "kh1_third",
                "kh1_fourth",
                "kh1_fifth",
            ],
        )
    }

    fn new_recom() -> Self {
        Self::new_for(
            RECOM_GAME,
            "KINGDOM HEARTS Re_Chain of Memories.exe",
            &["Recom"],
        )
    }

    fn new_kh2() -> Self {
        Self::new_for(
            KH2_GAME,
            "KINGDOM HEARTS II FINAL MIX.exe",
            &[
                "kh2_first",
                "kh2_second",
                "kh2_third",
                "kh2_fourth",
                "kh2_fifth",
                "kh2_sixth",
            ],
        )
    }

    fn new_bbs() -> Self {
        Self::new_for(
            BBS_GAME,
            "KINGDOM HEARTS Birth by Sleep FINAL MIX.exe",
            &["bbs_first", "bbs_second", "bbs_third", "bbs_fourth"],
        )
    }

    fn new_ddd() -> Self {
        Self::new_for(
            DDD_GAME,
            "KINGDOM HEARTS Dream Drop Distance.exe",
            &["kh3d_first", "kh3d_second", "kh3d_third", "kh3d_fourth"],
        )
    }

    fn new_for(game: &'static str, executable: &str, packages: &[&str]) -> Self {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("game");
        let stage = temp.path().join("stage");
        fs::create_dir_all(root.join("Image/dt")).unwrap();
        fs::create_dir(&stage).unwrap();
        let collection_executable = if game == DDD_GAME {
            "KINGDOM HEARTS HD 2.8 Final Chapter Prologue.exe"
        } else {
            "KINGDOM HEARTS HD 1.5+2.5 ReMIX.exe"
        };
        for name in [executable, collection_executable] {
            fs::write(root.join(name), pe()).unwrap();
        }
        let mut original_first = None;
        for (i, name) in packages.iter().enumerate() {
            let pair = if game == BBS_GAME && i == 0 {
                pair_with_plaintext_base("bbs_room0.arc", &bbs_arc_fixture())
            } else {
                pair(&format!("room{i}.ard"))
            };
            if i == 0 {
                original_first = Some(pair.clone());
            }
            fs::write(root.join(format!("Image/dt/{name}.hed")), pair.0).unwrap();
            fs::write(root.join(format!("Image/dt/{name}.pkg")), pair.1).unwrap();
        }
        let mut library = ModLibrary::default();
        let edition = edition_for_game(game).unwrap();
        let profile = library
            .create_game_profile(
                "Test",
                EditionId::new(edition).unwrap(),
                GameId::new(game).unwrap(),
            )
            .unwrap();
        Self {
            temp,
            root,
            stage,
            library,
            profile,
            job: Job::new("test".into(), true),
            game,
            first_package: packages[0].to_owned(),
            original_first: original_first.unwrap(),
        }
    }
    fn add(&mut self, id: &str, target: &str, restriction: &str) {
        let bytes = if target.to_ascii_lowercase().ends_with(".lua") {
            b"function _OnFrame() end".to_vec()
        } else if target.to_ascii_lowercase().ends_with(".dll") {
            pe_dll(0x71)
        } else {
            b"synthetic replacement".to_vec()
        };
        let hash = Digest::new(Sha256::digest(&bytes).into());
        let edition = edition_for_game(self.game).unwrap();
        let manifest = format!(
            r#"format_version = 1
id = "{id}"
name = "{id}"
version = "1.0.0"
authors = ["Moogle Workshop tests"]
[[variants]]
id = "default"
games = ["{game}"]
editions = ["{edition}"]
{restriction}
[[variants.operations]]
kind = "replace"
target = {{ path = "{target}" }}
source = "content/file.bin"
size = {size}
sha256 = "{hash}"
"#,
            size = bytes.len(),
            game = self.game,
        );
        let path = self.temp.path().join(format!("{id}.khmod"));
        let mut zip = zip::ZipWriter::new(fs::File::create(&path).unwrap());
        zip.start_file(
            moogle_mod_package::MANIFEST_NAME,
            SimpleFileOptions::default(),
        )
        .unwrap();
        zip.write_all(manifest.as_bytes()).unwrap();
        zip.start_file("content/file.bin", SimpleFileOptions::default())
            .unwrap();
        zip.write_all(&bytes).unwrap();
        zip.finish().unwrap();
        let record = package_record(&ModPackage::open(path, &PackageLimits::default()).unwrap());
        let key = record.key.clone();
        self.library.import_package(record).unwrap();
        self.library
            .assign_mod(self.profile, key.clone(), "default", 1)
            .unwrap();
        self.library
            .set_mod_enabled(self.profile, &key.mod_id, true)
            .unwrap();
    }
    fn apply(&self) -> Result<()> {
        apply(
            &self.library,
            self.profile,
            &self.root,
            "dt",
            &self.stage,
            &self.job,
            &mut || Ok(()),
        )
    }
    fn add_bbs_arc(&mut self) {
        assert_eq!(self.game, BBS_GAME);
        let bytes = b"replacement";
        let hash = Digest::new(Sha256::digest(bytes).into());
        let manifest = format!(
            r#"format_version = 2
id = "bbs.arc.mod"
name = "BBS ARC test"
version = "1.0.0"
authors = ["Moogle Workshop tests"]
[[variants]]
id = "default"
games = ["{BBS_GAME}"]
editions = ["{EDITION}"]
[[variants.operations]]
kind = "transform"
target = {{ path = "bbs_room0.arc", partition = "bbs_first" }}
[variants.operations.recipe]
format = "bbs_arc"
[[variants.operations.recipe.entries]]
selector = {{ by = "name", name = "first.bin" }}
action = {{ kind = "replace", source = "content/file.bin", size = {size}, sha256 = "{hash}" }}
"#,
            size = bytes.len(),
        );
        let path = self.temp.path().join("bbs-arc.khmod");
        let mut zip = zip::ZipWriter::new(fs::File::create(&path).unwrap());
        zip.start_file(
            moogle_mod_package::MANIFEST_NAME,
            SimpleFileOptions::default(),
        )
        .unwrap();
        zip.write_all(manifest.as_bytes()).unwrap();
        zip.start_file("content/file.bin", SimpleFileOptions::default())
            .unwrap();
        zip.write_all(bytes).unwrap();
        zip.finish().unwrap();
        let record = package_record(&ModPackage::open(path, &PackageLimits::default()).unwrap());
        let key = record.key.clone();
        self.library.import_package(record).unwrap();
        self.library
            .assign_mod(self.profile, key.clone(), "default", 1)
            .unwrap();
        self.library
            .set_mod_enabled(self.profile, &key.mod_id, true)
            .unwrap();
    }
    fn original(&self) {
        assert_eq!(
            fs::read(
                self.root
                    .join(format!("Image/dt/{}.hed", self.first_package)),
            )
            .unwrap(),
            self.original_first.0
        );
        assert_eq!(
            fs::read(
                self.root
                    .join(format!("Image/dt/{}.pkg", self.first_package)),
            )
            .unwrap(),
            self.original_first.1
        );
    }
}

#[test]
fn desktop_profile_pipeline_applies_and_restores_kh2_direct_replacements() {
    let mut fixture = Fixture::new_kh2();
    fixture.add("kh2.voice.mod", "remastered/room0.ard/voice.bin", "");
    fixture.apply().unwrap();
    let status = status(&fixture.root).unwrap();
    assert_eq!(status.transactions.len(), 1);
    assert_eq!(status.transactions[0].state, TransactionState::Committed);
    assert!(
        status.transactions[0]
            .files
            .iter()
            .all(|path| path.replace('\\', "/").contains("Image/dt/kh2_first."))
    );
    restore_originals(&fixture.root, &mut |_| InstallControl::Continue).unwrap();
    fixture.original();
}
#[test]
fn desktop_profile_pipeline_applies_restores_and_reuses_persisted_identity() {
    let mut f = Fixture::new();
    f.add("voice.mod", "remastered/room0.ard/voice.bin", "");
    f.apply().unwrap();
    let first = status(&f.root).unwrap();
    assert_eq!(first.transactions.len(), 1);
    assert_eq!(first.transactions[0].state, TransactionState::Committed);
    assert_eq!(first.transactions[0].files.len(), 2);
    ensure_launchable(&f.root).unwrap();
    f.apply().unwrap();
    assert_eq!(
        status(&f.root).unwrap().transactions[0].id,
        first.transactions[0].id
    );
    let id = FileInstaller::open_existing(&f.root)
        .unwrap()
        .unwrap()
        .installation_id();
    restore_originals(&f.root, &mut |_| InstallControl::Continue).unwrap();
    f.original();
    assert!(status(&f.root).unwrap().transactions.is_empty());
    f.apply().unwrap();
    assert_eq!(
        FileInstaller::open_existing(&f.root)
            .unwrap()
            .unwrap()
            .installation_id(),
        id
    );
    // Recovery does not need a profile or the source packages.
    f.library = ModLibrary::default();
    restore_originals(&f.root, &mut |_| InstallControl::Continue).unwrap();
    f.original();
}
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
        apply_with_runtime(
            &f.library,
            f.profile,
            &f.root,
            "dt",
            &f.stage,
            &f.job,
            &mut || panic!("review must not reach a write boundary"),
            false,
            consent,
        )
        .unwrap()
    };
    let Preparation::LuaConsent {
        key: first,
        scripts,
        ..
    } = review(&f, None)
    else {
        panic!("consent missing")
    };
    assert_eq!(scripts.len(), 1);
    fs::write(f.root.join("DBGHELP.dll"), b"existing loader").unwrap();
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
    assert_eq!(replacement_files, ["DBGHELP.dll", "LuaBackend.toml"]);
    fs::write(f.root.join("DBGHELP.dll"), b"updated existing loader").unwrap();
    let Preparation::LuaConsent {
        key: changed_key, ..
    } = review(&f, Some(&loader_key))
    else {
        panic!("changed original requires new consent")
    };
    assert_ne!(loader_key, changed_key);
    assert_eq!(
        fs::read(f.root.join("DBGHELP.dll")).unwrap(),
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

#[test]
fn existing_panacea_pipeline_skips_download_and_preserves_runtime_binaries() {
    let mut f = Fixture::new();
    f.add("voice.mod", "remastered/room0.ard/voice.bin", "");
    f.add("script.mod", "scripts/runtime.lua", "");
    let panacea = pe_dll(0x31);
    let backend = pe_dll(0x62);
    let settings = b"mod_path=C:\\mods\n\nenable_cache=True\n";
    let original_config = b"previous LuaBackend configuration";
    fs::write(f.root.join("DBGHELP.dll"), &panacea).unwrap();
    fs::write(f.root.join("LuaBackend.dll"), &backend).unwrap();
    fs::write(f.root.join("panacea_settings.txt"), settings).unwrap();
    fs::write(f.root.join("LuaBackend.toml"), original_config).unwrap();

    let Preparation::LuaConsent {
        key,
        existing_runtime,
        replacement_files,
        ..
    } = apply_with_runtime(
        &f.library,
        f.profile,
        &f.root,
        "dt",
        &f.stage,
        &f.job,
        &mut || panic!("review must not write"),
        true,
        None,
    )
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
        apply_with_runtime(
            &f.library,
            f.profile,
            &f.root,
            "dt",
            &f.stage,
            &f.job,
            &mut || Ok(()),
            true,
            Some(&key),
        )
        .unwrap(),
        Preparation::Ready
    ));
    assert_eq!(fs::read(f.root.join("DBGHELP.dll")).unwrap(), panacea);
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
    let cached_selection = f
        .stage
        .parent()
        .unwrap()
        .join("pc-hd-profile-cache")
        .join(&key);
    let cached_overlay = cached_selection.join("content/kh1/remastered/room0.ard/voice.bin");
    assert_eq!(fs::read(&cached_overlay).unwrap(), b"synthetic replacement");
    assert!(
        !f.root
            .join(".moogle-panacea/kh1/remastered/room0.ard/voice.bin")
            .exists()
    );
    assert!(matches!(
        apply_with_runtime(
            &f.library,
            f.profile,
            &f.root,
            "dt",
            &f.stage,
            &f.job,
            &mut || Ok(()),
            true,
            Some(&key),
        )
        .unwrap(),
        Preparation::Ready
    ));
    fs::remove_dir_all(&cached_selection).unwrap();
    assert!(matches!(
        apply_with_runtime(
            &f.library,
            f.profile,
            &f.root,
            "dt",
            &f.stage,
            &f.job,
            &mut || Ok(()),
            true,
            Some(&key),
        )
        .unwrap(),
        Preparation::Ready
    ));
    assert_eq!(fs::read(&cached_overlay).unwrap(), b"synthetic replacement");
    let mut changed_cache = fs::read(&cached_overlay).unwrap();
    changed_cache[0] ^= 0xff;
    fs::write(&cached_overlay, &changed_cache).unwrap();
    assert!(
        apply_with_runtime(
            &f.library,
            f.profile,
            &f.root,
            "dt",
            &f.stage,
            &f.job,
            &mut || Ok(()),
            true,
            Some(&key),
        )
        .unwrap_err()
        .contains("changed")
    );
    fs::write(&cached_overlay, b"synthetic replacement").unwrap();
    restore_originals(&f.root, &mut |_| InstallControl::Continue).unwrap();
    assert_eq!(fs::read(f.root.join("DBGHELP.dll")).unwrap(), panacea);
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

#[test]
fn native_plugin_pipeline_requires_consent_and_restores_panacea_configuration() {
    let mut f = Fixture::new();
    f.add("plugin.mod", "dlls/example.dll", "");
    let panacea = pe_dll(0x31);
    let settings = b"mod_path=C:\\user-mods\r\n\r\nenable_cache=True\r\n";
    fs::write(f.root.join("DBGHELP.dll"), &panacea).unwrap();
    fs::write(f.root.join("panacea_settings.txt"), settings).unwrap();

    let Preparation::LuaConsent {
        key,
        scripts,
        plugins,
        existing_runtime,
        replacement_files,
        ..
    } = apply_with_runtime(
        &f.library,
        f.profile,
        &f.root,
        "dt",
        &f.stage,
        &f.job,
        &mut || panic!("consent review must not write"),
        false,
        None,
    )
    .unwrap()
    else {
        panic!("native plugin review missing")
    };
    assert!(scripts.is_empty());
    assert_eq!(plugins, ["plugin.mod — dlls/example.dll"]);
    assert!(existing_runtime);
    assert_eq!(replacement_files, ["panacea_settings.txt"]);
    assert!(FileInstaller::open_existing(&f.root).unwrap().is_none());
    assert_eq!(
        fs::read(f.root.join("panacea_settings.txt")).unwrap(),
        settings
    );

    assert!(matches!(
        apply_with_runtime(
            &f.library,
            f.profile,
            &f.root,
            "dt",
            &f.stage,
            &f.job,
            &mut || Ok(()),
            false,
            Some(&key),
        )
        .unwrap(),
        Preparation::Ready
    ));
    let plugin = f.root.join(".moogle-panacea/kh1/dll/example.dll");
    assert!(plugin.is_file());
    assert_eq!(fs::read(f.root.join("DBGHELP.dll")).unwrap(), panacea);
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
    assert_eq!(fs::read(f.root.join("DBGHELP.dll")).unwrap(), panacea);
    assert!(!plugin.exists());
}

#[test]
fn data_overlay_pipeline_requests_missing_panacea_and_restores_existing_configuration() {
    let mut fixture = Fixture::new();
    fixture.add("overlay.mod", "new/virtual/asset.bin", "");
    let Preparation::LuaConsent {
        install_panacea,
        panacea_version,
        scripts,
        plugins,
        replacement_files,
        ..
    } = apply_with_runtime(
        &fixture.library,
        fixture.profile,
        &fixture.root,
        "dt",
        &fixture.stage,
        &fixture.job,
        &mut || panic!("consent review must not write"),
        false,
        None,
    )
    .unwrap()
    else {
        panic!("missing Panacea review was not returned")
    };
    assert!(install_panacea);
    assert_eq!(
        panacea_version.as_deref(),
        Some(moogle_external_tools::panacea::VERSION)
    );
    assert!(scripts.is_empty());
    assert!(plugins.is_empty());
    assert!(replacement_files.is_empty());
    assert!(
        FileInstaller::open_existing(&fixture.root)
            .unwrap()
            .is_none()
    );
    fixture.original();

    let panacea = pe_dll(0x31);
    let settings = b"mod_path=C:\\user-mods\n\nenable_cache=True\n";
    fs::write(fixture.root.join("DBGHELP.dll"), &panacea).unwrap();
    fs::write(fixture.root.join("panacea_settings.txt"), settings).unwrap();

    fixture.apply().unwrap();
    let overlay = fixture
        .root
        .join(".moogle-panacea/kh1/new/virtual/asset.bin");
    assert_eq!(
        fs::read(&overlay).unwrap(),
        b"synthetic replacement".as_slice()
    );
    assert_eq!(fs::read(fixture.root.join("DBGHELP.dll")).unwrap(), panacea);
    assert!(
        fs::read_to_string(fixture.root.join("panacea_settings.txt"))
            .unwrap()
            .contains(".moogle-panacea")
    );

    // Reusing and then disabling a profile must accept every path the adapter
    // placed in its own committed journal.
    play::prepare_for_play(
        &fixture.library,
        Some(fixture.profile),
        GAME,
        &fixture.root,
        &fixture.stage,
        &fixture.job,
        &mut || Ok(()),
    )
    .unwrap();
    play::prepare_for_play(
        &fixture.library,
        None,
        GAME,
        &fixture.root,
        &fixture.stage,
        &fixture.job,
        &mut || Ok(()),
    )
    .unwrap();
    assert!(!overlay.exists());
    assert_eq!(
        fs::read(fixture.root.join("panacea_settings.txt")).unwrap(),
        settings
    );
    assert_eq!(fs::read(fixture.root.join("DBGHELP.dll")).unwrap(), panacea);
    fixture.original();
}

#[test]
fn kh2_lua_profile_reaches_explicit_consent_without_partial_installation() {
    let mut f = Fixture::new_kh2();
    f.add("script.mod", "scripts/runtime.lua", "");
    let result = apply_with_runtime(
        &f.library,
        f.profile,
        &f.root,
        "dt",
        &f.stage,
        &f.job,
        &mut || panic!("consent review must not reach a write boundary"),
        false,
        None,
    )
    .unwrap();
    let Preparation::LuaConsent { scripts, .. } = result else {
        panic!("KH2 Lua profile did not request explicit consent")
    };
    assert_eq!(scripts.len(), 1);
    f.original();
    assert!(FileInstaller::open_existing(&f.root).unwrap().is_none());
    assert_eq!(fs::read_dir(&f.stage).unwrap().count(), 0);
}

#[test]
fn recom_lua_profile_reaches_explicit_consent_without_partial_installation() {
    let mut f = Fixture::new_recom();
    f.add("script.mod", "scripts/runtime.lua", "");
    let result = apply_with_runtime(
        &f.library,
        f.profile,
        &f.root,
        "dt",
        &f.stage,
        &f.job,
        &mut || panic!("consent review must not reach a write boundary"),
        false,
        None,
    )
    .unwrap();
    let Preparation::LuaConsent { scripts, .. } = result else {
        panic!("Re:Chain of Memories Lua profile did not request explicit consent")
    };
    assert_eq!(scripts.len(), 1);
    f.original();
    assert!(FileInstaller::open_existing(&f.root).unwrap().is_none());
    assert_eq!(fs::read_dir(&f.stage).unwrap().count(), 0);
}

#[test]
fn bbs_lua_profile_reaches_explicit_consent_without_partial_installation() {
    let mut f = Fixture::new_bbs();
    f.add("script.mod", "scripts/runtime.lua", "");
    let result = apply_with_runtime(
        &f.library,
        f.profile,
        &f.root,
        "dt",
        &f.stage,
        &f.job,
        &mut || panic!("consent review must not reach a write boundary"),
        false,
        None,
    )
    .unwrap();
    let Preparation::LuaConsent { scripts, .. } = result else {
        panic!("BBS Lua profile did not request explicit consent")
    };
    assert_eq!(scripts.len(), 1);
    f.original();
    assert!(FileInstaller::open_existing(&f.root).unwrap().is_none());
    assert_eq!(fs::read_dir(&f.stage).unwrap().count(), 0);
}

#[test]
fn ddd_lua_profile_reaches_explicit_consent_without_partial_installation() {
    let mut f = Fixture::new_ddd();
    f.add("script.mod", "scripts/runtime.lua", "");
    let result = apply_with_runtime(
        &f.library,
        f.profile,
        &f.root,
        "dt",
        &f.stage,
        &f.job,
        &mut || panic!("consent review must not reach a write boundary"),
        false,
        None,
    )
    .unwrap();
    let Preparation::LuaConsent { scripts, .. } = result else {
        panic!("Dream Drop Distance Lua profile did not request explicit consent")
    };
    assert_eq!(scripts.len(), 1);
    f.original();
    assert!(FileInstaller::open_existing(&f.root).unwrap().is_none());
    assert_eq!(fs::read_dir(&f.stage).unwrap().count(), 0);
}

#[test]
fn changed_game_process_before_commit_leaves_originals_and_no_journal() {
    let mut f = Fixture::new();
    f.add("voice.mod", "remastered/room0.ard/voice.bin", "");
    assert!(
        apply(
            &f.library,
            f.profile,
            &f.root,
            "dt",
            &f.stage,
            &f.job,
            &mut || Err("Game started".into())
        )
        .unwrap_err()
        .contains("Game started")
    );
    f.original();
    assert!(FileInstaller::open_existing(&f.root).unwrap().is_none());
}
#[test]
fn cancellation_and_variant_restrictions_block_writes() {
    for restriction in ["stores = [\"steam\"]", "builds = [\"wrong-build\"]", ""] {
        let mut f = Fixture::new();
        f.add("voice.mod", "remastered/room0.ard/voice.bin", restriction);
        if restriction.is_empty() {
            assert!(f.job.request_cancellation());
        }
        assert!(f.apply().is_err());
        f.original();
        assert!(FileInstaller::open_existing(&f.root).unwrap().is_none());
        assert_eq!(fs::read_dir(&f.stage).unwrap().count(), 0);
    }
}
#[test]
fn cancellation_during_package_verification_has_in_payload_checkpoints() {
    let mut f = Fixture::new();
    f.add("voice.mod", "remastered/room0.ard/voice.bin", "");
    let package = ModPackage::open(&f.library.packages[0].path, &PackageLimits::default()).unwrap();
    let mut calls = 0;
    assert!(
        package
            .verify_all_cancellable(&mut |_, _| {
                calls += 1;
                calls < 2
            })
            .is_err()
    );
    assert_eq!(calls, 2); // first checkpoint, then inside the payload writer
    f.original();
}

#[test]
fn unchanged_profile_is_verified_but_not_rebuilt_and_external_edits_block_reuse() {
    let mut f = Fixture::new();
    f.add("voice.mod", "remastered/room0.ard/voice.bin", "");
    f.apply().unwrap();
    let before = status(&f.root).unwrap().transactions[0].id;
    f.library.rename_profile(f.profile, "Renamed").unwrap();
    f.apply().unwrap();
    assert_eq!(status(&f.root).unwrap().transactions[0].id, before);
    let path = f.root.join("Image/dt/kh1_first.pkg");
    fs::write(&path, b"external change").unwrap();
    assert!(f.apply().is_err());
    assert_eq!(fs::read(path).unwrap(), b"external change");
}

#[test]
fn changed_profile_is_reconciled_and_disabling_all_mods_restores_originals() {
    let mut f = Fixture::new();
    f.add("voice.mod", "remastered/room0.ard/voice.bin", "");
    f.apply().unwrap();
    let before = status(&f.root).unwrap().transactions[0].id;
    f.add("other.mod", "remastered/room1.ard/voice.bin", "");
    f.apply().unwrap();
    assert_ne!(status(&f.root).unwrap().transactions[0].id, before);
    let profile = f
        .library
        .profiles
        .iter_mut()
        .find(|p| p.id == f.profile)
        .unwrap();
    for item in &mut profile.mods {
        item.enabled = false;
    }
    f.apply().unwrap();
    f.original();
    assert!(status(&f.root).unwrap().transactions.is_empty());
    assert!(
        FileInstaller::open_existing(&f.root)
            .unwrap()
            .unwrap()
            .transactions()
            .unwrap()
            .is_empty()
    );
}

#[test]
fn unsupported_switch_leaves_the_previous_snapshot_untouched() {
    let mut f = Fixture::new();
    f.add("voice.mod", "remastered/room0.ard/voice.bin", "");
    f.apply().unwrap();
    let before = status(&f.root).unwrap().transactions[0].id;
    let bytes = fs::read(f.root.join("Image/dt/kh1_first.pkg")).unwrap();
    f.add("script.mod", "scripts/runtime.lua", "");
    assert!(f.apply().is_err());
    assert_eq!(status(&f.root).unwrap().transactions[0].id, before);
    assert_eq!(
        fs::read(f.root.join("Image/dt/kh1_first.pkg")).unwrap(),
        bytes
    );
}

#[test]
fn bbs_play_restores_a_shared_snapshot_and_rejects_a_wrong_game_profile() {
    let mut f = Fixture::new();
    f.add("voice.mod", "remastered/room0.ard/voice.bin", "");
    f.apply().unwrap();
    play::prepare_for_play(
        &f.library,
        None,
        "kh-birth-by-sleep-final-mix",
        &f.root,
        &f.stage,
        &f.job,
        &mut || Ok(()),
    )
    .unwrap();
    assert!(status(&f.root).unwrap().transactions.is_empty());
    f.original();
    assert!(
        play::prepare_for_play(
            &f.library,
            Some(f.profile),
            "kh-birth-by-sleep-final-mix",
            &f.root,
            &f.stage,
            &f.job,
            &mut || Ok(())
        )
        .is_err()
    );
}

#[test]
fn bbs_play_routes_empty_and_lua_profiles_through_the_bbs_adapter() {
    let mut f = Fixture::new_bbs();
    play::prepare_for_play(
        &f.library,
        Some(f.profile),
        BBS_GAME,
        &f.root,
        &f.stage,
        &f.job,
        &mut || Ok(()),
    )
    .unwrap();
    f.add("script.mod", "scripts/runtime.lua", "");
    let error = play::prepare_for_play(
        &f.library,
        Some(f.profile),
        BBS_GAME,
        &f.root,
        &f.stage,
        &f.job,
        &mut || Ok(()),
    )
    .unwrap_err();
    assert_eq!(error, "Lua runtime consent required");
    f.original();
    assert!(FileInstaller::open_existing(&f.root).unwrap().is_none());
}

#[test]
fn recom_play_applies_a_direct_profile_and_no_profile_restores_it() {
    let mut f = Fixture::new_recom();
    f.add("recom.voice.mod", "remastered/room0.ard/voice.bin", "");
    play::prepare_for_play(
        &f.library,
        Some(f.profile),
        RECOM_GAME,
        &f.root,
        &f.stage,
        &f.job,
        &mut || Ok(()),
    )
    .unwrap();
    let installed = status(&f.root).unwrap();
    assert_eq!(installed.transactions.len(), 1);
    assert!(installed.transactions[0].files.iter().all(|path| {
        let path = path.replace('\\', "/").to_ascii_lowercase();
        path == "image/dt/recom.hed" || path == "image/dt/recom.pkg"
    }));
    play::prepare_for_play(
        &f.library,
        None,
        RECOM_GAME,
        &f.root,
        &f.stage,
        &f.job,
        &mut || Ok(()),
    )
    .unwrap();
    f.original();
    assert!(status(&f.root).unwrap().transactions.is_empty());
}

#[test]
fn bbs_play_applies_an_arc_profile_and_no_profile_restores_it() {
    let mut f = Fixture::new_bbs();
    f.add_bbs_arc();
    play::prepare_for_play(
        &f.library,
        Some(f.profile),
        BBS_GAME,
        &f.root,
        &f.stage,
        &f.job,
        &mut || Ok(()),
    )
    .unwrap();
    let installed = status(&f.root).unwrap();
    assert_eq!(installed.transactions.len(), 1);
    assert!(installed.transactions[0].files.iter().all(|path| {
        let path = path.replace('\\', "/").to_ascii_lowercase();
        path == "image/dt/bbs_first.hed" || path == "image/dt/bbs_first.pkg"
    }));
    let hed = fs::read(f.root.join("Image/dt/bbs_first.hed")).unwrap();
    let mut pkg = fs::File::open(f.root.join("Image/dt/bbs_first.pkg")).unwrap();
    let index = Index::read(&mut Cursor::new(hed), pkg.metadata().unwrap().len()).unwrap();
    let bundle = Bundle::read(&mut pkg, &index.entries()[0]).unwrap();
    let mut arc = Vec::new();
    bundle
        .copy_decoded_base(&mut pkg, &mut arc, &mut |_, _| true)
        .unwrap();
    assert_eq!(
        moogle_formats_bbs_arc::read_entry_bounded(
            &mut Cursor::new(&arc),
            arc.len() as u64,
            "first.bin",
            64,
            &|| false,
        )
        .unwrap(),
        b"replacement"
    );
    drop(pkg);
    play::prepare_for_play(
        &f.library,
        None,
        BBS_GAME,
        &f.root,
        &f.stage,
        &f.job,
        &mut || Ok(()),
    )
    .unwrap();
    f.original();
    assert!(status(&f.root).unwrap().transactions.is_empty());
}

#[test]
fn ddd_play_applies_a_direct_profile_and_no_profile_restores_it() {
    let mut f = Fixture::new_ddd();
    f.add("ddd.voice.mod", "remastered/room0.ard/voice.bin", "");
    play::prepare_for_play(
        &f.library,
        Some(f.profile),
        DDD_GAME,
        &f.root,
        &f.stage,
        &f.job,
        &mut || Ok(()),
    )
    .unwrap();
    let installed = status(&f.root).unwrap();
    assert_eq!(installed.transactions.len(), 1);
    assert!(installed.transactions[0].files.iter().all(|path| {
        let path = path.replace('\\', "/").to_ascii_lowercase();
        path == "image/dt/kh3d_first.hed" || path == "image/dt/kh3d_first.pkg"
    }));
    play::prepare_for_play(
        &f.library,
        None,
        DDD_GAME,
        &f.root,
        &f.stage,
        &f.job,
        &mut || Ok(()),
    )
    .unwrap();
    f.original();
    assert!(status(&f.root).unwrap().transactions.is_empty());
}

struct UnrealFixture {
    _temp: TempDir,
    root: PathBuf,
    stage: PathBuf,
    library: ModLibrary,
    profile: ProfileId,
    job: Job,
    game: &'static str,
    bytes: Vec<u8>,
}

impl UnrealFixture {
    fn new(game: &'static str) -> Self {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("game");
        let stage = temp.path().join("stage");
        fs::create_dir_all(&root).unwrap();
        fs::create_dir(&stage).unwrap();
        match game {
            BBS_02_GAME => {
                fs::write(
                    root.join("KINGDOM HEARTS HD 2.8 Final Chapter Prologue.exe"),
                    pe(),
                )
                .unwrap();
                let directory = root.join("KINGDOM HEARTS 0.2 Birth by Sleep");
                fs::create_dir_all(directory.join("Binaries/Win64")).unwrap();
                fs::create_dir_all(directory.join("Content/Paks")).unwrap();
                fs::write(
                    directory.join("Binaries/Win64/KINGDOM HEARTS 0.2 Birth by Sleep.exe"),
                    pe(),
                )
                .unwrap();
            }
            KH3_GAME => {
                let directory = root.join("KINGDOM HEARTS III");
                fs::create_dir_all(directory.join("Binaries/Win64")).unwrap();
                fs::create_dir_all(directory.join("Content/Paks")).unwrap();
                fs::write(
                    directory.join("Binaries/Win64/KINGDOM HEARTS III.exe"),
                    pe(),
                )
                .unwrap();
            }
            _ => unreachable!(),
        }
        let bytes = b"synthetic desktop unreal package".to_vec();
        let source = temp.path().join("source.pak");
        fs::write(&source, &bytes).unwrap();
        let digest = format!("{:x}", Sha256::digest(&bytes));
        let wrapped = crate::unreal_pak_package::wrap(
            &source,
            &digest,
            bytes.len() as u64,
            "https://mods.example/synthetic.pak",
            game,
            temp.path(),
            &|_, _| {},
        )
        .unwrap();
        let package = ModPackage::open(&wrapped.path, &PackageLimits::default()).unwrap();
        package.verify_all().unwrap();
        let record = package_record(&package);
        let key = record.key.clone();
        let mut library = ModLibrary::default();
        library.import_package(record).unwrap();
        let profile = library
            .create_game_profile(
                "Unreal test",
                EditionId::new(unreal_edition_for_game(game).unwrap()).unwrap(),
                GameId::new(game).unwrap(),
            )
            .unwrap();
        library
            .assign_mod(profile, key.clone(), "unreal-pak", 1)
            .unwrap();
        library.set_mod_enabled(profile, &key.mod_id, true).unwrap();
        Self {
            _temp: temp,
            root,
            stage,
            library,
            profile,
            job: Job::new("test".into(), true),
            game,
            bytes,
        }
    }
}

#[test]
fn unreal_play_applies_reuses_and_restores_profiles_for_both_games() {
    for game in [BBS_02_GAME, KH3_GAME] {
        let fixture = UnrealFixture::new(game);
        play::prepare_for_play(
            &fixture.library,
            Some(fixture.profile),
            fixture.game,
            &fixture.root,
            &fixture.stage,
            &fixture.job,
            &mut || Ok(()),
        )
        .unwrap();
        let first = status(&fixture.root).unwrap();
        assert_eq!(first.transactions.len(), 1);
        assert_eq!(first.transactions[0].files.len(), 1);
        assert!(moogle_adapter_unreal_pak::is_managed_install_path(
            &first.transactions[0].files[0]
        ));
        let installed = fixture.root.join(&first.transactions[0].files[0]);
        assert_eq!(fs::read(&installed).unwrap(), fixture.bytes);

        play::prepare_for_play(
            &fixture.library,
            Some(fixture.profile),
            fixture.game,
            &fixture.root,
            &fixture.stage,
            &fixture.job,
            &mut || Ok(()),
        )
        .unwrap();
        assert_eq!(
            status(&fixture.root).unwrap().transactions[0].id,
            first.transactions[0].id
        );

        play::prepare_for_play(
            &fixture.library,
            None,
            fixture.game,
            &fixture.root,
            &fixture.stage,
            &fixture.job,
            &mut || Ok(()),
        )
        .unwrap();
        assert!(status(&fixture.root).unwrap().transactions.is_empty());
        assert!(
            FileInstaller::open_existing(&fixture.root)
                .unwrap()
                .unwrap()
                .transactions()
                .unwrap()
                .is_empty()
        );
        assert!(!installed.exists());
    }
}

#[test]
fn cancellation_during_a_switch_preserves_the_previous_snapshot_and_can_retry() {
    let mut f = Fixture::new();
    f.add("voice.mod", "remastered/room0.ard/voice.bin", "");
    f.apply().unwrap();
    f.add("other.mod", "remastered/room1.ard/voice.bin", "");
    // Production creates a fresh job for every launch. Reopen the synthetic
    // fixture so this second apply represents a new cancellable operation,
    // rather than trying to cancel the already committed first operation.
    f.job.reopen_cancellation();
    assert!(
        apply(
            &f.library,
            f.profile,
            &f.root,
            "dt",
            &f.stage,
            &f.job,
            &mut || {
                assert!(f.job.request_cancellation());
                Ok(())
            }
        )
        .is_err()
    );
    let installer = FileInstaller::open_existing(&f.root).unwrap().unwrap();
    let installed = installer.transactions().unwrap();
    assert_eq!(installed.len(), 1);
    assert_eq!(installed[0].state(), TransactionState::Committed);
    installer
        .verify_committed(installed[0].id, &mut |_| InstallControl::Continue)
        .unwrap();
    drop(installed);
    drop(installer);

    f.job.reopen_cancellation();
    f.apply().unwrap();
    assert_eq!(status(&f.root).unwrap().transactions.len(), 1);
    restore_originals(&f.root, &mut |_| InstallControl::Continue).unwrap();
    f.original();
}
