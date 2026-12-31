use super::*;
use moogle_adapter_api::{AdapterError, ContentProvider};
use moogle_domain::{
    AssetTarget, ContentRef, Digest, InstallationId, ModId, PatchAction, PatchOperation, PatchPlan,
    VirtualPath,
};
use moogle_transaction::{FileInstaller, InstallControl};
use sha2::{Digest as _, Sha256};
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use tempfile::TempDir;

struct Provider(Vec<(Digest, Vec<u8>)>);

impl ContentProvider for Provider {
    fn copy_to(
        &self,
        content: &ContentRef,
        output: &mut dyn Write,
    ) -> std::result::Result<(), AdapterError> {
        let bytes = self
            .0
            .iter()
            .find(|(digest, _)| *digest == content.digest)
            .map(|(_, bytes)| bytes)
            .ok_or_else(|| AdapterError::Other("missing synthetic content".into()))?;
        output.write_all(bytes)?;
        Ok(())
    }
}

struct Fixture {
    _temp: TempDir,
    root: PathBuf,
    stage: PathBuf,
    game: &'static str,
    id: InstallationId,
}

impl Fixture {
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
        Self {
            _temp: temp,
            root,
            stage,
            game,
            id: InstallationId::new(),
        }
    }

    fn adapter(&self) -> UnrealPakAdapter {
        UnrealPakAdapter::open(self.game, &self.root, self.id, &mut |_| true).unwrap()
    }
}

fn pe() -> Vec<u8> {
    let mut bytes = vec![0; 0x188];
    bytes[..2].copy_from_slice(b"MZ");
    bytes[0x3c..0x40].copy_from_slice(&0x80_u32.to_le_bytes());
    bytes[0x80..0x84].copy_from_slice(b"PE\0\0");
    bytes[0x84..0x86].copy_from_slice(&0x8664_u16.to_le_bytes());
    bytes[0x86..0x88].copy_from_slice(&1_u16.to_le_bytes());
    bytes[0x94..0x96].copy_from_slice(&0xf0_u16.to_le_bytes());
    bytes[0x96..0x98].copy_from_slice(&0x22_u16.to_le_bytes());
    bytes[0x98..0x9a].copy_from_slice(&0x20b_u16.to_le_bytes());
    bytes
}

const MOVIES: &str = "KINGDOM HEARTS 0.2 Birth by Sleep/Content/CriMovie/main";

/// A mod with a video.
fn movie(id: &str, target: &str, bytes: &[u8]) -> PatchOperation {
    let mut operation = operation(id, bytes);
    operation.target = AssetTarget::Path(VirtualPath::new(target).unwrap());
    operation.action = PatchAction::Replace(operation.action.content_refs()[0].clone());
    operation
}

fn provider(files: &[&[u8]]) -> Provider {
    let digest = |bytes: &[u8]| Digest::new(Sha256::digest(bytes).into());
    let files = files.iter().map(|bytes| (digest(bytes), bytes.to_vec()));
    Provider(files.collect())
}

fn operation(id: &str, bytes: &[u8]) -> PatchOperation {
    let digest = Digest::new(Sha256::digest(bytes).into());
    let content = ContentRef {
        package: ModId::new(id).unwrap(),
        path: VirtualPath::new("content/mod.pak").unwrap(),
        size: bytes.len() as u64,
        digest,
    };
    PatchOperation {
        source_mod: content.package.clone(),
        target: AssetTarget::Path(
            VirtualPath::new(format!("{TARGET_PREFIX}{}.pak", digest.to_hex())).unwrap(),
        ),
        action: PatchAction::Add(content),
    }
}

#[test]
fn installs_and_rolls_back_owned_paks_for_both_games() {
    for game in [BBS_02_GAME, KH3_GAME] {
        let fixture = Fixture::new(game);
        let bytes = b"synthetic unreal package";
        let operation = operation("test.unreal", bytes);
        let digest = operation.action.content_refs()[0].digest;
        let plan = PatchPlan::new(fixture.id, vec![operation]).unwrap();
        let provider = Provider(vec![(digest, bytes.to_vec())]);
        let prepared = fixture
            .adapter()
            .prepare(&plan, &provider, &fixture.stage, &mut |_| true)
            .unwrap();
        let destination = prepared.build().changes[0].destination.clone();
        let transaction = prepared
            .install(&mut |_| true, &mut |_| InstallControl::Continue)
            .unwrap();
        assert_eq!(
            fs::read(fixture.root.join(destination.as_path())).unwrap(),
            bytes
        );
        drop(prepared);
        FileInstaller::open_existing(&fixture.root)
            .unwrap()
            .unwrap()
            .rollback(transaction, &mut |_| InstallControl::Continue)
            .unwrap();
        assert!(!fixture.root.join(destination.as_path()).exists());
    }
}

#[test]
fn deterministic_names_preserve_low_to_high_plan_order() {
    let fixture = Fixture::new(BBS_02_GAME);
    let first = b"lower priority";
    let second = b"higher priority";
    let operations = vec![operation("test.low", first), operation("test.high", second)];
    let provider = Provider(
        operations
            .iter()
            .zip([first.as_slice(), second.as_slice()])
            .map(|(operation, bytes)| (operation.action.content_refs()[0].digest, bytes.to_vec()))
            .collect(),
    );
    let plan = PatchPlan::new(fixture.id, operations).unwrap();
    let prepared = fixture
        .adapter()
        .prepare(&plan, &provider, &fixture.stage, &mut |_| true)
        .unwrap();
    let names = prepared
        .build()
        .changes
        .iter()
        .map(|change| {
            change
                .destination
                .as_path()
                .file_name()
                .unwrap()
                .to_string_lossy()
                .into_owned()
        })
        .collect::<Vec<_>>();
    assert!(names[0].starts_with("Moogle_000000_testlow_"));
    assert!(names[1].starts_with("Moogle_000001_testhigh_"));
    assert!(names.iter().all(|name| name.ends_with("_P.pak")));
}

#[test]
fn rejects_non_add_operations_and_cancellation_before_writes() {
    let fixture = Fixture::new(KH3_GAME);
    let bytes = b"pak";
    let mut replace = operation("test.replace", bytes);
    let content = replace.action.content_refs()[0].clone();
    replace.action = PatchAction::Replace(content);
    let plan = PatchPlan::new(fixture.id, vec![replace]).unwrap();
    assert!(
        fixture
            .adapter()
            .validate_plan(&plan, &mut |_| true)
            .is_err()
    );

    let add = operation("test.cancel", bytes);
    let digest = add.action.content_refs()[0].digest;
    let plan = PatchPlan::new(fixture.id, vec![add]).unwrap();
    let provider = Provider(vec![(digest, bytes.to_vec())]);
    assert!(
        fixture
            .adapter()
            .prepare(&plan, &provider, &fixture.stage, &mut |_| false)
            .is_err()
    );
    let mods = fixture.root.join("KINGDOM HEARTS III/Content/Paks/~mods");
    assert!(!mods.exists());
}

#[test]
fn snapshot_scope_accepts_only_adapter_owned_names() {
    for path in [
        "KINGDOM HEARTS 0.2 Birth by Sleep/Content/Paks/~mods/Moogle_000000_test_abcd_P.pak",
        "KINGDOM HEARTS III\\Content\\Paks\\~mods\\Moogle_000001_test_abcd_P.pak",
    ] {
        assert!(is_managed_install_path(path), "rejected {path}");
    }
    for path in [
        "KINGDOM HEARTS III/Content/Paks/base.pak",
        "KINGDOM HEARTS III/Content/Paks/~mods/user_P.pak",
        "KINGDOM HEARTS III/Content/Paks/~mods/Moogle_bad_P.pak/escape",
        "other/~mods/Moogle_000000_test_abcd_P.pak",
    ] {
        assert!(!is_managed_install_path(path), "accepted {path}");
    }
}

#[test]
fn the_videos_take_the_place_of_the_ones_of_the_game() {
    let fixture = Fixture::new(BBS_02_GAME);
    let folder = fixture.root.join(MOVIES);
    fs::create_dir_all(folder.join("DT")).unwrap();
    fs::write(folder.join("DT/Opening.usm"), b"original").unwrap();
    fs::write(folder.join("same.usm"), b"same").unwrap();
    let operations = vec![
        movie("test.low", &format!("{MOVIES}/dt/opening.usm"), b"low"),
        operation("test.voices", b"voices"),
        movie("test.high", &format!("{MOVIES}/dt/opening.usm"), b"high"),
        movie("test.high", &format!("{MOVIES}/same.usm"), b"same"),
        movie("test.high", &format!("{MOVIES}/new.usm"), b"new"),
    ];
    let plan = PatchPlan::new(fixture.id, operations).unwrap();
    let provider = provider(&[b"low", b"high", b"voices", b"same", b"new"]);
    let prepared = fixture
        .adapter()
        .prepare(&plan, &provider, &fixture.stage, &mut |_| true)
        .unwrap();
    assert_eq!(prepared.build().changes.len(), 3);
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();
    let read = |name: &str| fs::read(folder.join(name)).ok();
    assert_eq!(read("DT/Opening.usm").unwrap(), b"high");
    assert_eq!(read("new.usm").unwrap(), b"new");
    // Two names with other letters are two files in Linux.
    assert_eq!(fs::read_dir(folder.join("DT")).unwrap().count(), 1);

    // The store wrote the new video again, with its own.
    fs::write(folder.join("new.usm"), b"from the store").unwrap();
    let mut installer = FileInstaller::open_existing(&fixture.root)
        .unwrap()
        .unwrap();
    installer.set_shared_files(shared_file);
    installer
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(read("DT/Opening.usm").unwrap(), b"original");
    assert_eq!(read("new.usm").unwrap(), b"from the store");
    let mods = "KINGDOM HEARTS 0.2 Birth by Sleep/Content/Paks/~mods";
    let mods = fs::read_dir(fixture.root.join(mods));
    assert_eq!(mods.into_iter().flatten().count(), 0);
}

#[test]
fn other_loose_files_are_not_installed() {
    let fixture = Fixture::new(BBS_02_GAME);
    for target in [
        "CriMovie/main/a.usm",
        "KINGDOM HEARTS 0.2 Birth by Sleep/Content/CriMovie/main/a.exe",
        "KINGDOM HEARTS 0.2 Birth by Sleep/Binaries/Win64/a.usm",
        "KINGDOM HEARTS III/Content/CriMovie/main/a.usm",
    ] {
        let plan = PatchPlan::new(fixture.id, vec![movie("test", target, b"a")]).unwrap();
        let adapter = fixture.adapter();
        assert!(
            adapter.validate_plan(&plan, &mut |_| true).is_err(),
            "accepted {target}"
        );
    }
}
