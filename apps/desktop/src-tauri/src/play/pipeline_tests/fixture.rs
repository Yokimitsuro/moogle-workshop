use moogle_adapter_pc::{BBS_GAME, DDD_GAME, KH1_GAME, KH2_GAME, RECOM_GAME, edition_for_game};
use moogle_domain::{Digest, EditionId, GameId, ProfileId};
use moogle_formats_pc_package::path_hash;
use moogle_library::ModLibrary;
use moogle_mod_package::{ModPackage, PackageLimits};
use moogle_profile_planner::package_record;
use sha2::{Digest as _, Sha256};
use std::fs;
use std::io::Write as _;
use std::path::PathBuf;
use tempfile::TempDir;
use zip::write::SimpleFileOptions;

use crate::library::storage::PreparedFolders;
use crate::play::Result;
use crate::play::apply::{BeforeWrite, Preparation, Request};
use crate::play::jobs::Job;
use crate::play::launch::prepare_for_play;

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

pub(super) fn pe() -> Vec<u8> {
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

pub(super) fn pe_dll(marker: u8) -> Vec<u8> {
    let mut bytes = pe();
    bytes[0x96..0x98].copy_from_slice(&0x2022u16.to_le_bytes());
    bytes[0x100] = marker;
    bytes
}

pub(super) struct Fixture {
    pub(super) temp: TempDir,
    pub(super) root: PathBuf,
    pub(super) stage: PathBuf,
    pub(super) prepared: PreparedFolders,
    pub(super) library: ModLibrary,
    pub(super) profile: ProfileId,
    pub(super) job: Job,
    pub(super) game: &'static str,
    first_package: String,
    original_first: (Vec<u8>, Vec<u8>),
}

impl Fixture {
    pub(super) fn new() -> Self {
        Self::new_for(
            KH1_GAME,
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

    pub(super) fn new_recom() -> Self {
        Self::new_for(
            RECOM_GAME,
            "KINGDOM HEARTS Re_Chain of Memories.exe",
            &["Recom"],
        )
    }

    pub(super) fn new_kh2() -> Self {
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

    pub(super) fn new_bbs() -> Self {
        Self::new_for(
            BBS_GAME,
            "KINGDOM HEARTS Birth by Sleep FINAL MIX.exe",
            &["bbs_first", "bbs_second", "bbs_third", "bbs_fourth"],
        )
    }

    pub(super) fn new_ddd() -> Self {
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
        let prepared_folder = temp.path().join("prepared");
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
            prepared: PreparedFolders {
                current: prepared_folder,
                old: Vec::new(),
            },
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

    pub(super) fn add(&mut self, id: &str, target: &str, restriction: &str) {
        let bytes = if target.to_ascii_lowercase().ends_with(".lua") {
            b"function _OnFrame() end".to_vec()
        } else if target.to_ascii_lowercase().ends_with(".dll") {
            pe_dll(0x71)
        } else {
            b"synthetic replacement".to_vec()
        };
        self.add_file(id, target, restriction, &bytes);
    }

    pub(super) fn add_file(&mut self, id: &str, target: &str, restriction: &str, bytes: &[u8]) {
        let hash = Digest::new(Sha256::digest(bytes).into());
        let operation = format!(
            r#"[[variants.operations]]
kind = "replace"
target = {{ path = "{target}" }}
source = "content/file.bin"
size = {size}
sha256 = "{hash}"
"#,
            size = bytes.len(),
        );
        self.add_operation(id, restriction, &operation, Some(bytes));
    }

    /// A mod that copies a file of the game to another name.
    pub(super) fn add_copy(&mut self, id: &str, target: &str, original: &str) {
        let operation = format!(
            r#"[[variants.operations]]
kind = "copy_original"
target = {{ path = "{target}" }}
source = {{ path = "{original}" }}
"#
        );
        self.add_operation(id, "", &operation, None);
    }

    fn add_operation(
        &mut self,
        id: &str,
        restriction: &str,
        operation: &str,
        content: Option<&[u8]>,
    ) {
        let edition = edition_for_game(self.game).unwrap();
        let manifest = format!(
            r#"format_version = 4
id = "{id}"
name = "{id}"
version = "1.0.0"
authors = ["Moogle Workshop tests"]
[[variants]]
id = "default"
games = ["{game}"]
editions = ["{edition}"]
{restriction}
{operation}"#,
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
        if let Some(bytes) = content {
            zip.start_file("content/file.bin", SimpleFileOptions::default())
                .unwrap();
            zip.write_all(bytes).unwrap();
        }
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

    pub(super) fn enable(&mut self, id: &str, enabled: bool) {
        let id = moogle_domain::ModId::new(id).unwrap();
        self.library
            .set_mod_enabled(self.profile, &id, enabled)
            .unwrap();
    }

    pub(super) fn request(&self) -> Request<'_> {
        Request {
            library: &self.library,
            profile: Some(self.profile),
            root: &self.root,
            language: "dt",
            stage: &self.stage,
            prepared: &self.prepared,
            job: &self.job,
            prefer_direct_overlays: false,
            consent: None,
            approved: None,
        }
    }

    pub(super) fn apply(&self) -> Result<()> {
        self.request().apply_without_review(&mut || Ok(()))
    }

    /// The Play button. Nobody accepts the review.
    pub(super) fn play(
        &self,
        profile: Option<ProfileId>,
        game: &str,
        before_write: &mut BeforeWrite<'_>,
    ) -> Result<()> {
        let request = Request {
            profile,
            ..self.request()
        };
        match prepare_for_play(&request, game, before_write)? {
            Preparation::Ready => Ok(()),
            Preparation::LuaConsent { .. } => Err("Lua runtime consent required".into()),
        }
    }

    pub(super) fn add_bbs_arc(&mut self) {
        assert_eq!(self.game, BBS_GAME);
        let bytes = b"replacement";
        let hash = Digest::new(Sha256::digest(bytes).into());
        let edition = edition_for_game(BBS_GAME).unwrap();
        let manifest = format!(
            r#"format_version = 2
id = "bbs.arc.mod"
name = "BBS ARC test"
version = "1.0.0"
authors = ["Moogle Workshop tests"]
[[variants]]
id = "default"
games = ["{BBS_GAME}"]
editions = ["{edition}"]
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

    pub(super) fn original(&self) {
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
