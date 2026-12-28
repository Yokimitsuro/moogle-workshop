use moogle_domain::{
    ArchiveEntryAction, ArchiveEntryRecipe, ArchiveEntrySelector, ArchiveFormat, ArchiveRecipe,
    AssetPartition, AssetTarget, ContentRef, Digest, InstallationId, ModId, PatchAction,
    PatchOperation, PatchPlan, VirtualPath,
};
use moogle_formats_pc_package::{Bundle, Index, path_hash};
use sha2::{Digest as _, Sha256};
use std::fs;
use std::io::Cursor;
use std::path::PathBuf;
use tempfile::TempDir;

use super::operations::operation;
use crate::adapter::PcAdapter;
use crate::games::{self, BBS_GAME, DDD_GAME, KH1_GAME, KH2_GAME, RECOM_GAME};

pub(super) fn packages(game: &str) -> &'static [&'static str] {
    games::find(game).unwrap().packages
}

pub(super) fn put(bytes: &mut [u8], at: usize, value: u32) {
    bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

pub(super) fn fixture_pair(base: &str) -> (Vec<u8>, Vec<u8>) {
    let mut pkg = vec![0; 112];
    put(&mut pkg, 0, 4);
    put(&mut pkg, 4, 1);
    put(&mut pkg, 8, u32::MAX);
    put(&mut pkg, 12, 0x91827364);
    pkg[16..25].copy_from_slice(b"voice.bin");
    put(&mut pkg, 48, 68);
    put(&mut pkg, 52, 23);
    put(&mut pkg, 56, 20);
    put(&mut pkg, 60, u32::MAX);
    pkg[64..80].fill(0xa1);
    pkg[80..112].fill(0xb2);
    let mut hed = vec![0; 32];
    hed[..16].copy_from_slice(&path_hash(base));
    put(&mut hed, 24, 112);
    put(&mut hed, 28, 4);
    (hed, pkg)
}

pub(super) fn bar_fixture() -> Vec<u8> {
    let mut bytes = vec![0; 260];
    bytes[..4].copy_from_slice(b"BAR\x01");
    put(&mut bytes, 4, 2);
    bytes[16..18].copy_from_slice(&1_u16.to_le_bytes());
    bytes[20..24].copy_from_slice(b"ONE0");
    put(&mut bytes, 24, 128);
    put(&mut bytes, 28, 4);
    bytes[32..34].copy_from_slice(&2_u16.to_le_bytes());
    bytes[36..40].copy_from_slice(b"TWO0");
    put(&mut bytes, 40, 256);
    put(&mut bytes, 44, 4);
    bytes[128..132].copy_from_slice(b"old1");
    bytes[256..260].copy_from_slice(b"old2");
    bytes
}

pub(super) fn model_texture_bar_fixture() -> Vec<u8> {
    let mut bytes = vec![0; 267];
    bytes[..4].copy_from_slice(b"BAR\x01");
    put(&mut bytes, 4, 2);
    bytes[16..18].copy_from_slice(&4_u16.to_le_bytes());
    bytes[20..24].copy_from_slice(b"MDL0");
    put(&mut bytes, 24, 128);
    put(&mut bytes, 28, 9);
    bytes[32..34].copy_from_slice(&7_u16.to_le_bytes());
    bytes[36..40].copy_from_slice(b"TEX0");
    put(&mut bytes, 40, 256);
    put(&mut bytes, 44, 11);
    bytes[128..137].copy_from_slice(b"old-model");
    bytes[256..267].copy_from_slice(b"old-texture");
    bytes
}

fn bbs_arc_fixture(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"ARC\0");
    bytes.extend_from_slice(&1_u16.to_le_bytes());
    bytes.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    bytes.extend_from_slice(&[0; 8]);
    let mut offset = 16 + entries.len() * 32;
    for (name, payload) in entries {
        bytes.extend_from_slice(&0_u32.to_le_bytes());
        bytes.extend_from_slice(&(offset as u32).to_le_bytes());
        bytes.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        bytes.extend_from_slice(&[0; 4]);
        let mut raw = [0_u8; 16];
        raw[..name.len()].copy_from_slice(name.as_bytes());
        bytes.extend_from_slice(&raw);
        offset = (offset + payload.len() + 15) & !15;
    }
    for (_, payload) in entries {
        bytes.extend_from_slice(payload);
        bytes.resize((bytes.len() + 15) & !15, 0);
    }
    bytes
}

pub(super) fn nested_bar_fixture() -> Vec<u8> {
    let nested = bar_fixture();
    let mut bytes = vec![0; 128 + nested.len()];
    bytes[..4].copy_from_slice(b"BAR\x01");
    put(&mut bytes, 4, 1);
    bytes[16..18].copy_from_slice(&1_u16.to_le_bytes());
    bytes[20..24].copy_from_slice(b"NEST");
    put(&mut bytes, 24, 128);
    put(&mut bytes, 28, nested.len() as u32);
    bytes[128..].copy_from_slice(&nested);
    bytes
}

pub(super) fn plaintext_bar_pair(base: &str) -> (Vec<u8>, Vec<u8>) {
    plaintext_pair_with_bar(base, &bar_fixture())
}

pub(super) fn plaintext_pair_with_bar(base: &str, bar: &[u8]) -> (Vec<u8>, Vec<u8>) {
    let padded_base = (bar.len() + 15) & !15;
    let total = 64 + padded_base + 32;
    let mut pkg = vec![0; total];
    put(&mut pkg, 0, bar.len() as u32);
    put(&mut pkg, 4, 1);
    put(&mut pkg, 8, u32::MAX - 1);
    put(&mut pkg, 12, 0x91827364);
    pkg[16..25].copy_from_slice(b"voice.bin");
    put(&mut pkg, 48, (64 + bar.len()) as u32);
    put(&mut pkg, 52, 23);
    put(&mut pkg, 56, 20);
    put(&mut pkg, 60, u32::MAX);
    pkg[64..64 + bar.len()].copy_from_slice(bar);
    pkg[64 + padded_base..].fill(0xb2);
    let mut hed = vec![0; 32];
    hed[..16].copy_from_slice(&path_hash(base));
    put(&mut hed, 24, total as u32);
    put(&mut hed, 28, bar.len() as u32);
    (hed, pkg)
}

pub(super) fn encoded_pair_with_bar(base: &str, bar: &[u8]) -> (Vec<u8>, Vec<u8>) {
    let padded_base = (bar.len() + 15) & !15;
    let mut pkg = vec![0; 16 + padded_base];
    put(&mut pkg, 0, bar.len() as u32);
    put(&mut pkg, 4, 0);
    put(&mut pkg, 8, u32::MAX);
    put(&mut pkg, 12, 0x91827364);
    let mut hed = vec![0; 32];
    hed[..16].copy_from_slice(&path_hash(base));
    put(&mut hed, 24, pkg.len() as u32);
    put(&mut hed, 28, bar.len() as u32);

    // Decoding zeros gives the key for this header, which is then used to encode.
    let index = Index::read(&mut Cursor::new(&hed), pkg.len() as u64).unwrap();
    let bundle = Bundle::read(&mut Cursor::new(&pkg), &index.entries()[0]).unwrap();
    let mut xor_stream = Vec::new();
    bundle
        .copy_decoded_base(&mut Cursor::new(&pkg), &mut xor_stream, &mut |_, _| true)
        .unwrap();
    assert_eq!(xor_stream.len(), bar.len());
    for (encoded, (plain, mask)) in pkg[16..16 + bar.len()]
        .iter_mut()
        .zip(bar.iter().zip(xor_stream))
    {
        *encoded = plain ^ mask;
    }
    (hed, pkg)
}

pub(super) fn kh1_ard_fixture() -> Vec<u8> {
    let mut bytes = vec![0xCC; 512];
    put(&mut bytes, 0, 32);
    for index in 0..=32 {
        let offset = if index <= 5 {
            160
        } else {
            224 + (index as u32 - 6) * 8
        };
        put(&mut bytes, 4 + index * 4, offset);
    }
    bytes[160..224].fill(0);
    bytes[160..168].copy_from_slice(b"old.mdls");
    bytes[192..200].copy_from_slice(b"old.mset");
    bytes
}

fn test_hex(value: &str) -> Vec<u8> {
    let (pairs, remainder) = value.as_bytes().as_chunks::<2>();
    assert!(remainder.is_empty(), "test vector must contain byte pairs");
    pairs
        .iter()
        .map(|pair| {
            let digit = |byte| match byte {
                b'0'..=b'9' => byte - b'0',
                b'a'..=b'f' => byte - b'a' + 10,
                b'A'..=b'F' => byte - b'A' + 10,
                _ => panic!("invalid test vector"),
            };
            (digit(pair[0]) << 4) | digit(pair[1])
        })
        .collect()
}

pub(super) fn encoded_remastered_bar_pair(base: &str) -> (Vec<u8>, Vec<u8>) {
    const ENCODED_BAR: &str = "3F6B8887D2FB4A446ED3833285395CBA1074FDF3D89F382028D55568CB879C840FF53F52E851E16F1F77448527E74C8147E916F35C54E3EBE31E08F94EF2EE48";
    let mut pkg = vec![0; 80];
    put(&mut pkg, 0, 4);
    put(&mut pkg, 4, 1);
    put(&mut pkg, 8, (-2_i32) as u32);
    put(&mut pkg, 12, 0x7856_3412);
    pkg[16..27].copy_from_slice(b"archive.bin");
    put(&mut pkg, 48, 68);
    put(&mut pkg, 52, 0x1122_3344);
    put(&mut pkg, 56, 260);
    put(&mut pkg, 60, 64);
    pkg[64..68].copy_from_slice(b"base");
    pkg[68..80].fill(0xcd);
    pkg.extend(test_hex(ENCODED_BAR));
    let mut hed = vec![0; 32];
    hed[..16].copy_from_slice(&path_hash(base));
    put(&mut hed, 24, pkg.len() as u32);
    put(&mut hed, 28, 4);
    (hed, pkg)
}

fn fake_pe() -> Vec<u8> {
    let mut pe = vec![0; 0x188];
    pe[..2].copy_from_slice(b"MZ");
    put(&mut pe, 0x3c, 0x80);
    pe[0x80..0x84].copy_from_slice(b"PE\0\0");
    pe[0x84..0x86].copy_from_slice(&0x8664u16.to_le_bytes());
    pe[0x86..0x88].copy_from_slice(&1u16.to_le_bytes());
    pe[0x94..0x96].copy_from_slice(&0xf0u16.to_le_bytes());
    pe[0x96..0x98].copy_from_slice(&0x22u16.to_le_bytes());
    pe[0x98..0x9a].copy_from_slice(&0x20bu16.to_le_bytes());
    pe
}

pub(super) struct Fixture {
    pub(super) temp: TempDir,
    pub(super) game: PathBuf,
    pub(super) stage: PathBuf,
    pub(super) id: InstallationId,
}

impl Fixture {
    pub(super) fn new() -> Self {
        let temp = TempDir::new().unwrap();
        let game = temp.path().join("game");
        let stage = temp.path().join("stage");
        fs::create_dir_all(game.join("Image/dt")).unwrap();
        fs::create_dir(&stage).unwrap();
        for name in [
            "KINGDOM HEARTS FINAL MIX.exe",
            "KINGDOM HEARTS HD 1.5+2.5 ReMIX.exe",
        ] {
            fs::write(game.join(name), fake_pe()).unwrap();
        }
        for (i, name) in packages(KH1_GAME).iter().enumerate() {
            let (h, p) = fixture_pair(&format!("room{i}.ard"));
            fs::write(game.join(format!("Image/dt/{name}.hed")), h).unwrap();
            fs::write(game.join(format!("Image/dt/{name}.pkg")), p).unwrap();
        }
        Self {
            temp,
            game,
            stage,
            id: InstallationId::new(),
        }
    }

    pub(super) fn adapter(&self) -> PcAdapter {
        PcAdapter::open(KH1_GAME, &self.game, "dt", self.id, &mut |_| true).unwrap()
    }

    pub(super) fn plan(&self, extra: Option<&str>) -> PatchPlan {
        let mut operations = vec![operation(
            "remastered/room0.ard/voice.bin",
            b"replacement voice",
        )];
        if let Some(path) = extra {
            operations.push(operation(path, b"replacement voice"));
        }
        PatchPlan::new(self.id, operations).unwrap()
    }

    pub(super) fn assert_original(&self) {
        for (i, name) in packages(KH1_GAME).iter().enumerate() {
            let (h, p) = fixture_pair(&format!("room{i}.ard"));
            assert_eq!(
                fs::read(self.game.join(format!("Image/dt/{name}.hed"))).unwrap(),
                h
            );
            assert_eq!(
                fs::read(self.game.join(format!("Image/dt/{name}.pkg"))).unwrap(),
                p
            );
        }
    }
}

pub(super) struct RecomFixture {
    _temp: TempDir,
    pub(super) game: PathBuf,
    pub(super) stage: PathBuf,
    pub(super) id: InstallationId,
    pub(super) original: (Vec<u8>, Vec<u8>),
}

impl RecomFixture {
    pub(super) fn new() -> Self {
        let temp = TempDir::new().unwrap();
        let game = temp.path().join("game");
        let stage = temp.path().join("stage");
        fs::create_dir_all(game.join("Image/dt")).unwrap();
        fs::create_dir(&stage).unwrap();
        for name in [
            "KINGDOM HEARTS Re_Chain of Memories.exe",
            "KINGDOM HEARTS HD 1.5+2.5 ReMIX.exe",
        ] {
            fs::write(game.join(name), fake_pe()).unwrap();
        }
        let original = fixture_pair("recom_room0.ard");
        fs::write(game.join("Image/dt/Recom.hed"), &original.0).unwrap();
        fs::write(game.join("Image/dt/Recom.pkg"), &original.1).unwrap();
        Self {
            _temp: temp,
            game,
            stage,
            id: InstallationId::new(),
            original,
        }
    }

    pub(super) fn adapter(&self) -> PcAdapter {
        PcAdapter::open(RECOM_GAME, &self.game, "dt", self.id, &mut |_| true).unwrap()
    }

    pub(super) fn plan(&self) -> PatchPlan {
        PatchPlan::new(
            self.id,
            vec![operation(
                "remastered/recom_room0.ard/voice.bin",
                b"replacement voice",
            )],
        )
        .unwrap()
    }
}

pub(super) struct DddFixture {
    _temp: TempDir,
    pub(super) game: PathBuf,
    pub(super) stage: PathBuf,
    pub(super) id: InstallationId,
    pub(super) original: (Vec<u8>, Vec<u8>),
}

impl DddFixture {
    pub(super) fn new() -> Self {
        let temp = TempDir::new().unwrap();
        let game = temp.path().join("game");
        let stage = temp.path().join("stage");
        fs::create_dir_all(game.join("Image/dt")).unwrap();
        fs::create_dir(&stage).unwrap();
        for name in [
            "KINGDOM HEARTS Dream Drop Distance.exe",
            "KINGDOM HEARTS HD 2.8 Final Chapter Prologue.exe",
        ] {
            fs::write(game.join(name), fake_pe()).unwrap();
        }
        let mut original = None;
        for (index, name) in packages(DDD_GAME).iter().enumerate() {
            let pair = fixture_pair(&format!("ddd_room{index}.ard"));
            if index == 0 {
                original = Some(pair.clone());
            }
            fs::write(game.join(format!("Image/dt/{name}.hed")), &pair.0).unwrap();
            fs::write(game.join(format!("Image/dt/{name}.pkg")), &pair.1).unwrap();
        }
        Self {
            _temp: temp,
            game,
            stage,
            id: InstallationId::new(),
            original: original.unwrap(),
        }
    }

    pub(super) fn adapter(&self) -> PcAdapter {
        PcAdapter::open(DDD_GAME, &self.game, "dt", self.id, &mut |_| true).unwrap()
    }

    pub(super) fn plan(&self) -> PatchPlan {
        PatchPlan::new(
            self.id,
            vec![operation(
                "remastered/ddd_room0.ard/voice.bin",
                b"replacement voice",
            )],
        )
        .unwrap()
    }
}

pub(super) struct Kh2Fixture {
    _temp: TempDir,
    pub(super) game: PathBuf,
    pub(super) stage: PathBuf,
    pub(super) id: InstallationId,
}

impl Kh2Fixture {
    pub(super) fn new() -> Self {
        let temp = TempDir::new().unwrap();
        let game = temp.path().join("game");
        let stage = temp.path().join("stage");
        fs::create_dir_all(game.join("Image/dt")).unwrap();
        fs::create_dir(&stage).unwrap();
        for name in [
            "KINGDOM HEARTS II FINAL MIX.exe",
            "KINGDOM HEARTS HD 1.5+2.5 ReMIX.exe",
        ] {
            fs::write(game.join(name), fake_pe()).unwrap();
        }
        for (index, name) in packages(KH2_GAME).iter().enumerate() {
            let (hed, pkg) = fixture_pair(&format!("kh2_room{index}.ard"));
            fs::write(game.join(format!("Image/dt/{name}.hed")), hed).unwrap();
            fs::write(game.join(format!("Image/dt/{name}.pkg")), pkg).unwrap();
        }
        Self {
            _temp: temp,
            game,
            stage,
            id: InstallationId::new(),
        }
    }

    pub(super) fn adapter(&self) -> PcAdapter {
        PcAdapter::open(KH2_GAME, &self.game, "dt", self.id, &mut |_| true).unwrap()
    }

    pub(super) fn plan(&self) -> PatchPlan {
        PatchPlan::new(
            self.id,
            vec![operation(
                "remastered/kh2_room0.ard/voice.bin",
                b"replacement voice",
            )],
        )
        .unwrap()
    }

    pub(super) fn assert_original(&self) {
        for (index, name) in packages(KH2_GAME).iter().enumerate() {
            let (hed, pkg) = fixture_pair(&format!("kh2_room{index}.ard"));
            assert_eq!(
                fs::read(self.game.join(format!("Image/dt/{name}.hed"))).unwrap(),
                hed
            );
            assert_eq!(
                fs::read(self.game.join(format!("Image/dt/{name}.pkg"))).unwrap(),
                pkg
            );
        }
    }
}

pub(super) struct BbsFixture {
    _temp: TempDir,
    pub(super) game: PathBuf,
    pub(super) stage: PathBuf,
    pub(super) id: InstallationId,
    pub(super) original: (Vec<u8>, Vec<u8>),
}

impl BbsFixture {
    pub(super) fn new() -> Self {
        let temp = TempDir::new().unwrap();
        let game = temp.path().join("game");
        let stage = temp.path().join("stage");
        fs::create_dir_all(game.join("Image/dt")).unwrap();
        fs::create_dir(&stage).unwrap();
        for name in [
            "KINGDOM HEARTS Birth by Sleep FINAL MIX.exe",
            "KINGDOM HEARTS HD 1.5+2.5 ReMIX.exe",
        ] {
            fs::write(game.join(name), fake_pe()).unwrap();
        }
        let arc = bbs_arc_fixture(&[("first.bin", b"old"), ("keep.dat", b"keep")]);
        let original = plaintext_pair_with_bar("bbs_room0.arc", &arc);
        for (index, name) in packages(BBS_GAME).iter().enumerate() {
            let pair = if index == 0 {
                original.clone()
            } else {
                fixture_pair(&format!("bbs_room{index}.arc"))
            };
            fs::write(game.join(format!("Image/dt/{name}.hed")), pair.0).unwrap();
            fs::write(game.join(format!("Image/dt/{name}.pkg")), pair.1).unwrap();
        }
        Self {
            _temp: temp,
            game,
            stage,
            id: InstallationId::new(),
            original,
        }
    }

    pub(super) fn adapter(&self) -> PcAdapter {
        PcAdapter::open(BBS_GAME, &self.game, "dt", self.id, &mut |_| true).unwrap()
    }

    pub(super) fn plan(&self) -> PatchPlan {
        let replacement = b"replacement";
        let content = ContentRef {
            package: ModId::new("test.bbs-arc").unwrap(),
            path: VirtualPath::new("content/replacement.bin").unwrap(),
            size: replacement.len() as u64,
            digest: Digest::new(Sha256::digest(replacement).into()),
        };
        PatchPlan::new(
            self.id,
            vec![PatchOperation {
                source_mod: content.package.clone(),
                target: AssetTarget::PartitionedPath {
                    partition: AssetPartition::new("bbs_first").unwrap(),
                    path: VirtualPath::new("bbs_room0.arc").unwrap(),
                },
                action: PatchAction::Transform(ArchiveRecipe {
                    format: ArchiveFormat::BbsArc,
                    entries: vec![ArchiveEntryRecipe {
                        selector: ArchiveEntrySelector::Name("first.bin".into()),
                        action: ArchiveEntryAction::Replace(content),
                    }],
                }),
            }],
        )
        .unwrap()
    }
}
