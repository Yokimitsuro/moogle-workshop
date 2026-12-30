use flate2::Compression;
use flate2::write::ZlibEncoder;
use sha1::{Digest as _, Sha1};
use std::fs;
use std::io::{Cursor, Write as _};
use std::path::PathBuf;
use tempfile::TempDir;

use crate::writer::write_text;
use crate::{Error, Key, MAGIC, Pak, PakWriter};

const KEY: &str = "0x000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f";
const OTHER_KEY: &str = "0xff0102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f";

fn key() -> Key {
    Key::parse(KEY).unwrap()
}

fn contents(pak: &Pak, path: &str) -> Vec<u8> {
    let entry = pak.entries().iter().find(|entry| entry.path == path);
    let mut output = Vec::new();
    pak.read(entry.unwrap(), &mut output, &mut |_| true)
        .unwrap();
    output
}

fn saved(temp: &TempDir, bytes: &[u8]) -> PathBuf {
    let path = temp.path().join("game.pak");
    fs::write(&path, bytes).unwrap();
    path
}

/// A PAK like the ones of the games: compressed in blocks, and encrypted.
fn game_pak(version: u32, mount: &str, files: &[(&str, &[u8])], block: usize) -> Vec<u8> {
    let mut pak = Vec::new();
    let mut index = Vec::new();
    write_text(mount, &mut index);
    index.extend((files.len() as u32).to_le_bytes());
    for (name, bytes) in files {
        let offset = pak.len() as u64;
        let parts: Vec<Vec<u8>> = bytes
            .chunks(block)
            .map(|part| {
                let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
                encoder.write_all(part).unwrap();
                encoder.finish().unwrap()
            })
            .collect();
        let header = 8 + 8 + 8 + 4 + 20 + 4 + 16 * parts.len() + 1 + 4;
        let (mut data, mut blocks) = (Vec::new(), Vec::new());
        for part in parts {
            let start = (pak.len() + header + data.len()) as u64;
            let shift = if version > 4 { offset } else { 0 };
            blocks.push((start - shift, start - shift + part.len() as u64));
            let mut part = part;
            key().encrypt(&mut part);
            data.extend(part);
        }
        let mut description = Vec::new();
        for number in [offset, data.len() as u64, bytes.len() as u64] {
            description.extend(number.to_le_bytes());
        }
        description.extend(1_u32.to_le_bytes());
        description.extend(Sha1::digest(&data));
        description.extend((blocks.len() as u32).to_le_bytes());
        for (start, end) in blocks {
            description.extend(start.to_le_bytes());
            description.extend(end.to_le_bytes());
        }
        description.push(1);
        description.extend((block as u32).to_le_bytes());
        assert_eq!(description.len(), header);
        write_text(name, &mut index);
        index.extend(&description);
        pak.extend(&description);
        pak.extend(&data);
    }
    index.resize(index.len().next_multiple_of(16), 0);
    let digest = Sha1::digest(&index);
    key().encrypt(&mut index);
    let offset = pak.len() as u64;
    pak.extend(&index);
    pak.push(1);
    pak.extend(MAGIC.to_le_bytes());
    pak.extend(version.to_le_bytes());
    pak.extend(offset.to_le_bytes());
    pak.extend((index.len() as u64).to_le_bytes());
    pak.extend(digest);
    pak
}

#[test]
fn the_files_of_a_game_are_read_with_its_key() {
    let temp = tempfile::tempdir().unwrap();
    let long: Vec<u8> = (0..100_000_u32).flat_map(u32::to_le_bytes).collect();
    let files: [(&str, &[u8]); 2] = [("Content/a.uasset", b"short"), ("Content/Ñ.uexp", &long)];
    for version in [4, 5] {
        let path = saved(
            &temp,
            &game_pak(version, "../../../TresGame/", &files, 65_536),
        );
        let pak = Pak::open(&path, Some(&key())).unwrap();
        assert_eq!(contents(&pak, "TresGame/Content/a.uasset"), b"short");
        assert_eq!(contents(&pak, "TresGame/Content/Ñ.uexp"), long);

        assert!(matches!(Pak::open(&path, None), Err(Error::NeedsKey)));
        let other = Key::parse(OTHER_KEY).unwrap();
        assert!(matches!(
            Pak::open(&path, Some(&other)),
            Err(Error::WrongKey)
        ));

        let entry = &pak.entries()[1];
        let stopped = pak.read(entry, &mut Vec::new(), &mut |_| false);
        assert!(matches!(stopped, Err(Error::Cancelled)));
    }
}

#[test]
fn a_new_pak_can_be_read_without_a_key() {
    let temp = tempfile::tempdir().unwrap();
    let long = vec![7; 3_000_000];
    let mut writer = PakWriter::new(Vec::new());
    let mut done = 0;
    let mut progress = |bytes| {
        done += bytes;
        true
    };
    for (path, bytes) in [
        ("TresGame/Content/a.uasset", b"one".as_slice()),
        ("TresGame/Content/日本.uexp", &long),
        ("TresGame/empty.txt", b""),
    ] {
        let input = &mut Cursor::new(bytes);
        writer.add(path, input, &mut progress).unwrap();
    }
    assert_eq!(done, 3_000_003);
    let path = saved(&temp, &writer.finish().unwrap());
    let pak = Pak::open(&path, None).unwrap();
    assert_eq!(pak.entries().len(), 3);
    assert_eq!(contents(&pak, "TresGame/Content/a.uasset"), b"one");
    assert_eq!(contents(&pak, "TresGame/Content/日本.uexp"), long);
    assert!(contents(&pak, "TresGame/empty.txt").is_empty());
}

#[test]
fn a_key_can_be_written_in_several_ways() {
    let encrypted = |key: &str| {
        let mut bytes = b"sixteen letters.".to_vec();
        Key::parse(key).unwrap().encrypt(&mut bytes);
        bytes
    };
    let letters = "abcdefghijklmnopqrstuvwxyz012345";
    let hex = "6162636465666768696a6b6c6d6e6f707172737475767778797a303132333435";
    let base64 = "YWJjZGVmZ2hpamtsbW5vcHFyc3R1dnd4eXowMTIzNDU=";
    for same in [hex, &format!(" 0x{}\n", hex.to_uppercase()), base64] {
        assert_eq!(encrypted(same), encrypted(letters), "{same}");
    }
    for wrong in ["", "0x", "short", &hex[2..], &format!("{letters}6")] {
        assert!(matches!(Key::parse(wrong), Err(Error::NotAKey)), "{wrong}");
    }
    assert_eq!(format!("{:?}", key()), "Key");
}

#[test]
fn a_file_cannot_go_out_of_the_folder() {
    let temp = tempfile::tempdir().unwrap();
    for (mount, name) in [
        ("../../../", "../evil.dll"),
        ("../../../../", "evil.dll"),
        ("../../../", "C:/evil.dll"),
        ("../../../", "a//b"),
        ("../../../", "a/b\\..\\..\\..\\c"),
    ] {
        let path = saved(&temp, &game_pak(4, mount, &[(name, b"x")], 16));
        let opened = Pak::open(&path, Some(&key()));
        assert!(matches!(opened, Err(Error::Damaged(_))), "{mount}{name}");
    }
}

#[test]
fn a_damaged_pak_is_refused() {
    let temp = tempfile::tempdir().unwrap();
    let good = game_pak(4, "../../../", &[("a.txt", b"text")], 16);
    let end = good.len();
    let opened = |bytes: &[u8]| Pak::open(&saved(&temp, bytes), Some(&key()));
    assert!(opened(&good).is_ok());
    assert!(opened(b"text").is_err());
    assert!(opened(&good[..end - 1]).is_err());
    // The version, the place and the size of the index, and its digest.
    for at in [end - 40, end - 30, end - 22, end - 5] {
        let mut bad = good.clone();
        bad[at] ^= 0x7f;
        assert!(opened(&bad).is_err(), "{at}");
    }
}
