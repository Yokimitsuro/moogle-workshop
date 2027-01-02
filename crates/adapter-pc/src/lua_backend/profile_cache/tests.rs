use moogle_adapter_api::ContentProvider;
use moogle_domain::{ContentRef, Digest};
use sha2::{Digest as _, Sha256};
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, SystemTime};
use tempfile::TempDir;

use super::unused::LAST_USE;
use super::*;
use crate::error::{Error, Result};
use crate::games::KH1_GAME;
use crate::lua_backend::{BackendInputs, Overlay, overlay};

/// Serves `content-<package path>` and counts how often it is read.
#[derive(Default)]
struct Content(AtomicUsize);

impl ContentProvider for Content {
    fn copy_to(
        &self,
        content: &ContentRef,
        output: &mut dyn Write,
    ) -> std::result::Result<(), moogle_adapter_api::AdapterError> {
        self.0.fetch_add(1, Ordering::Relaxed);
        output
            .write_all(&bytes(content.path.as_str()))
            .map_err(|error| moogle_adapter_api::AdapterError::Other(error.to_string()))
    }
}

fn bytes(name: &str) -> Vec<u8> {
    format!("content-{name}").into_bytes()
}

fn overlays(files: &[(&str, &str)]) -> Vec<Overlay> {
    files
        .iter()
        .map(|(target, name)| {
            let content = ContentRef {
                package: moogle_domain::ModId::new("test.mod").unwrap(),
                path: moogle_domain::VirtualPath::new(*name).unwrap(),
                size: bytes(name).len() as u64,
                digest: Digest::new(Sha256::digest(bytes(name)).into()),
            };
            overlay(KH1_GAME, target, content).unwrap()
        })
        .collect()
}

struct Fixture {
    temp: TempDir,
    content: Content,
}

impl Fixture {
    fn new() -> Self {
        let temp = tempfile::tempdir().unwrap();
        std::fs::create_dir(temp.path().join("game")).unwrap();
        Self {
            temp,
            content: Content::default(),
        }
    }

    fn cache(&self) -> PathBuf {
        self.temp.path().join("cache")
    }

    fn folder(&self, key: u8) -> PathBuf {
        self.cache().join(Digest::new([key; 32]).to_string())
    }

    fn prepare(&self, key: u8, files: &[(&str, &str)]) -> Result<PathBuf> {
        prepare(
            &self.cache(),
            &self.temp.path().join("game"),
            Digest::new([key; 32]),
            &BackendInputs::new(&[], &[], &overlays(files)),
            &self.content,
            &mut |_| true,
        )
    }

    fn verified(&self, key: u8) -> bool {
        verify_profile_cache(&self.cache(), Digest::new([key; 32]), &mut |_| true).unwrap()
    }

    fn reads(&self) -> usize {
        self.content.0.load(Ordering::Relaxed)
    }
}

#[test]
fn a_changed_profile_only_reads_the_files_that_are_new() {
    let f = Fixture::new();
    let first = f
        .prepare(1, &[("a.bin", "one"), ("sub/b.bin", "two")])
        .unwrap();
    assert_eq!(f.reads(), 2);
    // The same key is verified and used as it is.
    assert_eq!(f.prepare(1, &[("a.bin", "one")]).unwrap(), first);
    assert_eq!(f.reads(), 2);

    let second = f
        .prepare(2, &[("a.bin", "three"), ("moved/b.bin", "two")])
        .unwrap();
    assert_eq!(f.reads(), 3);
    assert!(f.verified(1) && f.verified(2));
    let read = |root: &Path, name: &str| std::fs::read(root.join("kh1").join(name)).unwrap();
    assert_eq!(read(&first, "a.bin"), bytes("one"));
    assert_eq!(read(&second, "a.bin"), bytes("three"));
    assert_eq!(read(&second, "moved/b.bin"), bytes("two"));
    // Deleting one profile leaves the shared bytes of the other.
    std::fs::remove_dir_all(f.folder(1)).unwrap();
    assert!(f.verified(2));
    assert_eq!(
        std::fs::read_dir(f.cache()).unwrap().count(),
        1,
        "temporary folders must not remain"
    );
}

#[test]
fn a_damaged_file_never_spreads_to_another_profile() {
    let f = Fixture::new();
    let first = f.prepare(1, &[("a.bin", "one")]).unwrap();
    let mut changed = bytes("one");
    changed[0] ^= 0xff;
    std::fs::write(first.join("kh1/a.bin"), &changed).unwrap();
    let second = f.prepare(2, &[("a.bin", "one")]).unwrap();
    assert_eq!(
        std::fs::read(second.join("kh1/a.bin")).unwrap(),
        bytes("one")
    );
    assert!(!f.verified(1));
    assert!(f.verified(2));
    f.prepare(1, &[("a.bin", "one")]).unwrap();
    assert!(f.verified(1));
}

#[test]
fn aliases_and_cancellation_leave_no_folder_behind() {
    let f = Fixture::new();
    assert!(matches!(
        f.prepare(1, &[("a.bin", "one"), ("A.bin", "two")]),
        Err(Error::Invalid("duplicate profile cache destination"))
    ));
    let files = overlays(&[("a.bin", "one")]);
    assert!(matches!(
        prepare(
            &f.cache(),
            &f.temp.path().join("game"),
            Digest::new([1; 32]),
            &BackendInputs::new(&[], &[], &files),
            &f.content,
            &mut |event| event.phase != "caching-profile",
        ),
        Err(Error::Cancelled)
    ));
    assert_eq!(std::fs::read_dir(f.cache()).unwrap().count(), 0);
}

#[test]
fn cleaning_keeps_recent_active_and_unknown_folders() {
    let f = Fixture::new();
    let now = SystemTime::now();
    let used = |key: u8, installation: &str, age: u64| {
        f.prepare(key, &[("a.bin", "one")]).unwrap();
        let note = f.folder(key).join(LAST_USE);
        std::fs::write(&note, installation).unwrap();
        File::options()
            .write(true)
            .open(&note)
            .unwrap()
            .set_modified(now - Duration::from_secs(age))
            .unwrap();
    };
    // The only folder of another installation is old, but may be active.
    used(100, "other", 9_999);
    used(101, "other", 10_000);
    for key in 0..8 {
        used(key, "game", u64::from(key));
    }
    f.prepare(200, &[("a.bin", "one")]).unwrap();
    std::fs::remove_file(f.folder(200).join(LAST_USE)).unwrap();
    std::fs::write(f.cache().join("unrelated.txt"), b"keep").unwrap();

    assert_eq!(prune_profile_caches(&f.cache()).unwrap(), 3);
    for key in [0, 1, 2, 3, 4, 5, 100, 200] {
        assert!(f.verified(key), "{key}");
    }
    for key in [6, 7, 101] {
        assert!(!f.folder(key).exists(), "{key}");
    }
    assert!(f.cache().join("unrelated.txt").exists());
    assert_eq!(prune_profile_caches(&f.cache()).unwrap(), 0);
    // After moving the mods, only the ones that a game can be reading stay.
    assert_eq!(keep_active_profile_caches(&f.cache()).unwrap(), 5);
    assert!(f.verified(0) && f.verified(100));
}

#[test]
fn the_files_of_a_game_are_deleted_when_it_does_not_read_them() {
    let f = Fixture::new();
    f.prepare(1, &[("a.bin", "one")]).unwrap();
    f.prepare(2, &[("a.bin", "two")]).unwrap();
    let game = f.temp.path().join("game");
    let other = f.temp.path().join("other");
    std::fs::create_dir(&other).unwrap();
    forget_profile_caches(&f.cache(), &other).unwrap();
    assert!(f.verified(1) && f.verified(2));
    forget_profile_caches(&f.cache(), &game).unwrap();
    assert!(!f.cache().exists());
}

#[test]
fn plugins_keep_their_settings_and_share_their_data() {
    let f = Fixture::new();
    let files = [
        ("dll/plugin.ini", "settings"),
        ("dll/looks/first.dds", "picture"),
    ];
    let first = f.prepare(1, &files).unwrap().join("kh1/dll");
    assert_eq!(f.reads(), 2);

    // What a plugin writes while the game is open.
    std::fs::write(first.join("plugin.ini"), b"chosen by the player").unwrap();
    std::fs::write(first.join("plugin.log"), b"the game was opened").unwrap();
    assert!(f.verified(1));
    f.prepare(1, &files).unwrap();
    assert_eq!(f.reads(), 2);
    let settings = || std::fs::read(first.join("plugin.ini")).unwrap();
    assert_eq!(settings(), b"chosen by the player");

    // Another profile starts with the settings of the mod, and has the same picture.
    let second = f.prepare(2, &files).unwrap().join("kh1/dll");
    assert_eq!(f.reads(), 3);
    assert_eq!(
        std::fs::read(second.join("plugin.ini")).unwrap(),
        bytes("settings")
    );
    assert!(!second.join("plugin.log").exists());
    assert_eq!(settings(), b"chosen by the player");

    // Nobody accepted this one.
    std::fs::write(second.join("other.dll"), b"another plugin").unwrap();
    assert!(!f.verified(2));
    std::fs::remove_file(second.join("other.dll")).unwrap();
    assert!(f.verified(2));
    let picture = second.join("looks/first.dds");
    std::fs::remove_file(&picture).unwrap();
    std::fs::write(&picture, b"damaged").unwrap();
    assert!(!f.verified(2) && f.verified(1));
}
