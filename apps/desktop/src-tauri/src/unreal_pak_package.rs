//! Builds a native, fully verifiable wrapper around one opaque Unreal PAK.

use moogle_adapter_unreal_pak::{BBS_02_GAME, KH3_GAME, TARGET_PREFIX, edition_for_game};
use serde::Serialize;
use sha2::{Digest as _, Sha256};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

pub struct WrappedPak {
    pub path: PathBuf,
    pub sha256: String,
    pub size: u64,
}

#[derive(Serialize)]
struct Manifest<'a> {
    format_version: u32,
    id: String,
    name: String,
    version: String,
    authors: [&'a str; 1],
    description: &'a str,
    variants: [Variant<'a>; 1],
}

#[derive(Serialize)]
struct Variant<'a> {
    id: &'a str,
    games: [&'a str; 1],
    editions: [&'a str; 1],
    operations: [Operation<'a>; 1],
}

#[derive(Serialize)]
struct Operation<'a> {
    kind: &'a str,
    target: Target,
    source: &'a str,
    size: u64,
    sha256: &'a str,
}

#[derive(Serialize)]
struct Target {
    path: String,
}

pub fn wrap(
    source: &Path,
    source_sha256: &str,
    source_size: u64,
    url: &str,
    game: &str,
    directory: &Path,
    progress: &dyn Fn(u64, u64),
) -> Result<WrappedPak, String> {
    let edition = edition_for_game(game).ok_or(
        "Unreal PAK imports currently support Birth by Sleep 0.2 and KINGDOM HEARTS III only.",
    )?;
    if source_sha256.len() != 64
        || !source_sha256.bytes().all(|byte| byte.is_ascii_hexdigit())
        || source_size == 0
    {
        return Err("Downloaded PAK identity is invalid.".into());
    }
    let game_tag = match game {
        BBS_02_GAME => "bbs02",
        KH3_GAME => "kh3",
        _ => unreachable!("edition_for_game accepted an unknown game"),
    };
    let output = directory.join(format!("{source_sha256}-{game_tag}.khmod"));
    let manifest = Manifest {
        format_version: 1,
        id: format!("external.unreal-pak.{game_tag}.{}", &source_sha256[..32]),
        name: display_name(url),
        version: format!("0.0.0+sha.{}", &source_sha256[..16]),
        authors: ["External source"],
        description: "Opaque Unreal Engine patch package imported from an external HTTPS source.",
        variants: [Variant {
            id: "unreal-pak",
            games: [game],
            editions: [edition],
            operations: [Operation {
                kind: "add",
                target: Target {
                    path: format!("{TARGET_PREFIX}{source_sha256}.pak"),
                },
                source: "content/mod.pak",
                size: source_size,
                sha256: source_sha256,
            }],
        }],
    };
    let manifest = toml::to_string(&manifest).map_err(|error| error.to_string())?;
    let file = File::create_new(&output).map_err(|error| error.to_string())?;
    let mut archive = ZipWriter::new(file);
    archive
        .start_file(
            "khmod.toml",
            SimpleFileOptions::default().compression_method(CompressionMethod::Deflated),
        )
        .map_err(|error| error.to_string())?;
    archive
        .write_all(manifest.as_bytes())
        .map_err(|error| error.to_string())?;
    archive
        .start_file(
            "content/mod.pak",
            SimpleFileOptions::default()
                .compression_method(CompressionMethod::Stored)
                .large_file(true),
        )
        .map_err(|error| error.to_string())?;
    let mut input = File::open(source).map_err(|error| error.to_string())?;
    let mut hasher = Sha256::new();
    let mut copied = 0_u64;
    let mut buffer = [0_u8; 256 * 1024];
    loop {
        let count = input.read(&mut buffer).map_err(|error| error.to_string())?;
        if count == 0 {
            break;
        }
        copied = copied
            .checked_add(count as u64)
            .ok_or("Downloaded PAK size overflowed.")?;
        if copied > source_size {
            return Err("Downloaded PAK changed while it was being wrapped.".into());
        }
        archive
            .write_all(&buffer[..count])
            .map_err(|error| error.to_string())?;
        hasher.update(&buffer[..count]);
        progress(copied, source_size);
    }
    if copied != source_size || format!("{:x}", hasher.finalize()) != source_sha256 {
        return Err("Downloaded PAK changed while it was being wrapped.".into());
    }
    let file = archive.finish().map_err(|error| error.to_string())?;
    file.sync_all().map_err(|error| error.to_string())?;
    progress(source_size, source_size);
    let size = fs::metadata(&output)
        .map_err(|error| error.to_string())?
        .len();
    let sha256 = hash_file(&output)?;
    Ok(WrappedPak {
        path: output,
        sha256,
        size,
    })
}

fn display_name(url: &str) -> String {
    reqwest::Url::parse(url)
        .ok()
        .and_then(|url| {
            url.path_segments()?
                .next_back()
                .filter(|name| !name.is_empty())
                .map(|name| {
                    if name.to_ascii_lowercase().ends_with(".pak") {
                        name[..name.len() - 4].to_owned()
                    } else {
                        name.to_owned()
                    }
                })
        })
        .filter(|name| !name.trim().is_empty())
        .unwrap_or_else(|| "Imported Unreal PAK".into())
}

fn hash_file(path: &Path) -> Result<String, String> {
    let mut file = File::open(path).map_err(|error| error.to_string())?;
    let mut hasher = Sha256::new();
    let mut buffer = [0_u8; 256 * 1024];
    loop {
        let count = file.read(&mut buffer).map_err(|error| error.to_string())?;
        if count == 0 {
            break;
        }
        hasher.update(&buffer[..count]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use moogle_mod_package::{ModPackage, PackageLimits};

    #[test]
    fn wrapper_is_native_verified_and_game_specific() {
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("download.pak");
        fs::write(&source, b"synthetic opaque pak").unwrap();
        let digest = hash_file(&source).unwrap();
        let wrapped = wrap(
            &source,
            &digest,
            20,
            "https://mods.example/Example.PAK",
            BBS_02_GAME,
            temp.path(),
            &|_, _| {},
        )
        .unwrap();
        let package = ModPackage::open(&wrapped.path, &PackageLimits::default()).unwrap();
        package.verify_all().unwrap();
        let manifest = package.manifest();
        assert_eq!(manifest.name, "Example");
        assert_eq!(manifest.variants[0].games[0].as_str(), BBS_02_GAME);
        assert_eq!(manifest.variants[0].editions[0].as_str(), "pc-hd-2.8");
    }

    #[test]
    fn wrapper_rejects_unsupported_games_before_creating_output() {
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("download.pak");
        fs::write(&source, b"pak").unwrap();
        let digest = hash_file(&source).unwrap();
        assert!(
            wrap(
                &source,
                &digest,
                3,
                "https://mods.example/test.pak",
                "kh1-final-mix",
                temp.path(),
                &|_, _| {},
            )
            .is_err()
        );
        assert_eq!(fs::read_dir(temp.path()).unwrap().count(), 1);
    }
}
