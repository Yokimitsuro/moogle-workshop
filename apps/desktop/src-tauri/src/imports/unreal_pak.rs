//! Builds native, fully verifiable wrappers around opaque Unreal PAK sources.

use moogle_adapter_unreal_pak::{BBS_02_GAME, KH3_GAME, TARGET_PREFIX, edition_for_game};
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};
use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

const MAX_SOURCE_BYTES: u64 = 8 * 1024 * 1024 * 1024;
const MAX_PAK_BYTES: u64 = 8 * 1024 * 1024 * 1024;
const MAX_TOTAL_PAK_BYTES: u64 = 16 * 1024 * 1024 * 1024;
const MAX_PAK_FILES: usize = 256;
const MAX_COMPRESSION_RATIO: u64 = 200;

pub struct WrappedPak {
    pub path: PathBuf,
    pub sha256: String,
    pub size: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PakSourceReview {
    pub title: String,
    pub source_sha256: String,
    pub source_size: u64,
    pub files: Vec<PakFileReview>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PakFileReview {
    pub archive_path: String,
    pub size: u64,
    pub sha256: String,
}

#[derive(Serialize)]
struct Manifest {
    format_version: u32,
    id: String,
    name: String,
    version: String,
    authors: Vec<String>,
    description: String,
    variants: Vec<Variant>,
}

#[derive(Serialize)]
struct Variant {
    id: String,
    games: Vec<String>,
    editions: Vec<String>,
    operations: Vec<Operation>,
}

#[derive(Serialize)]
struct Operation {
    kind: String,
    target: Target,
    source: String,
    size: u64,
    sha256: String,
}

#[derive(Serialize)]
struct Target {
    path: String,
}

pub fn inspect_source(
    source: &Path,
    progress: &dyn Fn(u64, u64),
) -> Result<PakSourceReview, String> {
    validate_source(source)?;
    let extension = source
        .extension()
        .and_then(|value| value.to_str())
        .map(str::to_ascii_lowercase)
        .ok_or("The selected PAK source has no extension.")?;
    match extension.as_str() {
        "pak" => inspect_single_pak(source, progress),
        "zip" => inspect_pak_zip(source, progress),
        _ => Err("Select an absolute .pak file or .zip PAK bundle.".into()),
    }
}

fn validate_source(source: &Path) -> Result<(), String> {
    if !source.is_absolute() {
        return Err("Select an absolute PAK source path.".into());
    }
    let metadata = fs::symlink_metadata(source).map_err(|error| error.to_string())?;
    if !metadata.is_file() || metadata.file_type().is_symlink() {
        return Err("The selected PAK source must be a regular file.".into());
    }
    if metadata.len() == 0 || metadata.len() > MAX_SOURCE_BYTES {
        return Err("The selected PAK source has an unsafe size.".into());
    }
    Ok(())
}

fn inspect_single_pak(
    source: &Path,
    progress: &dyn Fn(u64, u64),
) -> Result<PakSourceReview, String> {
    let source_size = fs::metadata(source)
        .map_err(|error| error.to_string())?
        .len();
    if source_size > MAX_PAK_BYTES {
        return Err("The selected PAK exceeds the safe size limit.".into());
    }
    let source_sha256 = hash_reader(
        File::open(source).map_err(|error| error.to_string())?,
        source_size,
        0,
        source_size,
        progress,
    )?;
    Ok(PakSourceReview {
        title: file_stem_title(source),
        source_sha256: source_sha256.clone(),
        source_size,
        files: vec![PakFileReview {
            archive_path: source
                .file_name()
                .and_then(|value| value.to_str())
                .unwrap_or("mod.pak")
                .to_owned(),
            size: source_size,
            sha256: source_sha256,
        }],
    })
}

fn inspect_pak_zip(source: &Path, progress: &dyn Fn(u64, u64)) -> Result<PakSourceReview, String> {
    let source_size = fs::metadata(source)
        .map_err(|error| error.to_string())?
        .len();
    let mut archive = ZipArchive::new(File::open(source).map_err(|error| error.to_string())?)
        .map_err(|error| format!("Invalid ZIP archive: {error}"))?;
    let mut entries = Vec::new();
    let mut names = BTreeSet::new();
    let mut total_pak_bytes = 0_u64;
    let mut contains_legacy_manifest = false;
    for index in 0..archive.len() {
        let entry = archive.by_index(index).map_err(|error| error.to_string())?;
        if entry.is_dir() {
            continue;
        }
        if entry.name().contains('\\') {
            return Err("The ZIP contains a non-portable file path.".into());
        }
        let enclosed = entry
            .enclosed_name()
            .ok_or("The ZIP contains an unsafe file path.")?;
        let archive_path = enclosed.to_string_lossy().replace('\\', "/");
        if enclosed
            .file_name()
            .and_then(|value| value.to_str())
            .is_some_and(|value| value.eq_ignore_ascii_case("mod.yml"))
        {
            contains_legacy_manifest = true;
        }
        if !archive_path.to_ascii_lowercase().ends_with(".pak") {
            continue;
        }
        if entries.len() >= MAX_PAK_FILES {
            return Err(format!(
                "The ZIP contains more than {MAX_PAK_FILES} PAK files."
            ));
        }
        if entry.size() == 0 || entry.size() > MAX_PAK_BYTES {
            return Err(format!("PAK entry {archive_path} has an unsafe size."));
        }
        if entry.size()
            > entry
                .compressed_size()
                .saturating_mul(MAX_COMPRESSION_RATIO)
                .saturating_add(1024 * 1024)
        {
            return Err(format!(
                "PAK entry {archive_path} has a suspicious compression ratio."
            ));
        }
        total_pak_bytes = total_pak_bytes
            .checked_add(entry.size())
            .ok_or("The total PAK size overflowed.")?;
        if total_pak_bytes > MAX_TOTAL_PAK_BYTES {
            return Err("The PAK bundle exceeds the safe total size limit.".into());
        }
        if !names.insert(archive_path.to_ascii_lowercase()) {
            return Err("The ZIP contains duplicate PAK paths.".into());
        }
        entries.push((archive_path, entry.size()));
    }
    if contains_legacy_manifest {
        return Err(
            "This ZIP contains mod.yml and must be imported as a legacy mod archive.".into(),
        );
    }
    if entries.is_empty() {
        return Err("The ZIP does not contain any PAK files.".into());
    }
    let total_work = source_size
        .checked_add(total_pak_bytes)
        .ok_or("The PAK inspection size overflowed.")?;
    let source_sha256 = hash_reader(
        File::open(source).map_err(|error| error.to_string())?,
        source_size,
        0,
        total_work,
        progress,
    )?;
    let mut completed = source_size;
    let mut files = Vec::with_capacity(entries.len());
    let mut hashes = BTreeSet::new();
    for (archive_path, size) in entries {
        let entry = archive
            .by_name(&archive_path)
            .map_err(|error| error.to_string())?;
        let sha256 = hash_reader(entry, size, completed, total_work, progress)?;
        if !hashes.insert(sha256.clone()) {
            return Err("The ZIP contains duplicate PAK contents.".into());
        }
        completed += size;
        files.push(PakFileReview {
            archive_path,
            size,
            sha256,
        });
    }
    progress(total_work, total_work);
    Ok(PakSourceReview {
        title: file_stem_title(source),
        source_sha256,
        source_size,
        files,
    })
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
    let mut review = inspect_source(source, &|_, _| {})?;
    if review.source_sha256 != source_sha256 || review.source_size != source_size {
        return Err("Downloaded PAK identity is invalid.".into());
    }
    review.title = display_name(url);
    wrap_reviewed_source(source, &review, game, directory, progress)
}

pub fn wrap_local(
    source: &Path,
    expected_sha256: &str,
    game: &str,
    directory: &Path,
    progress: &dyn Fn(u64, u64),
) -> Result<WrappedPak, String> {
    let review = inspect_source(source, &|_, _| {})?;
    if review.source_sha256 != expected_sha256 {
        return Err("The selected PAK source changed after it was reviewed.".into());
    }
    wrap_reviewed_source(source, &review, game, directory, progress)
}

fn wrap_reviewed_source(
    source: &Path,
    review: &PakSourceReview,
    game: &str,
    directory: &Path,
    progress: &dyn Fn(u64, u64),
) -> Result<WrappedPak, String> {
    let edition = edition_for_game(game).ok_or(
        "Unreal PAK imports currently support Birth by Sleep 0.2 and KINGDOM HEARTS III only.",
    )?;
    let game_tag = match game {
        BBS_02_GAME => "bbs02",
        KH3_GAME => "kh3",
        _ => unreachable!("edition_for_game accepted an unknown game"),
    };
    let output = directory.join(format!("{}-{game_tag}.khmod", review.source_sha256));
    let operations = review
        .files
        .iter()
        .enumerate()
        .map(|(index, file)| Operation {
            kind: "add".into(),
            target: Target {
                path: format!("{TARGET_PREFIX}{}.pak", file.sha256),
            },
            source: format!("content/paks/{index:03}.pak"),
            size: file.size,
            sha256: file.sha256.clone(),
        })
        .collect();
    let manifest = Manifest {
        format_version: 1,
        id: format!(
            "external.unreal-pak.{game_tag}.{}",
            &review.source_sha256[..32]
        ),
        name: review.title.clone(),
        version: format!("0.0.0+sha.{}", &review.source_sha256[..16]),
        authors: vec!["External source".into()],
        description: if review.files.len() == 1 {
            "Opaque Unreal Engine patch package imported from a user-selected source.".into()
        } else {
            format!(
                "Opaque Unreal Engine patch bundle containing {} PAK files.",
                review.files.len()
            )
        },
        variants: vec![Variant {
            id: "unreal-pak".into(),
            games: vec![game.into()],
            editions: vec![edition.into()],
            operations,
        }],
    };
    let manifest = toml::to_string(&manifest).map_err(|error| error.to_string())?;
    let file = File::create_new(&output).map_err(|error| error.to_string())?;
    let mut output_archive = ZipWriter::new(file);
    output_archive
        .start_file(
            "khmod.toml",
            SimpleFileOptions::default().compression_method(CompressionMethod::Deflated),
        )
        .map_err(|error| error.to_string())?;
    output_archive
        .write_all(manifest.as_bytes())
        .map_err(|error| error.to_string())?;
    let total = review.files.iter().try_fold(0_u64, |total, file| {
        total.checked_add(file.size).ok_or("PAK size overflow")
    })?;
    let mut completed = 0_u64;
    if source
        .extension()
        .and_then(|value| value.to_str())
        .is_some_and(|value| value.eq_ignore_ascii_case("pak"))
    {
        write_pak_entry(
            &mut output_archive,
            File::open(source).map_err(|error| error.to_string())?,
            &review.files[0],
            0,
            &mut completed,
            total,
            progress,
        )?;
    } else {
        let mut source_archive =
            ZipArchive::new(File::open(source).map_err(|error| error.to_string())?)
                .map_err(|error| error.to_string())?;
        for (index, file) in review.files.iter().enumerate() {
            let entry = source_archive
                .by_name(&file.archive_path)
                .map_err(|error| error.to_string())?;
            write_pak_entry(
                &mut output_archive,
                entry,
                file,
                index,
                &mut completed,
                total,
                progress,
            )?;
        }
    }
    let file = output_archive.finish().map_err(|error| error.to_string())?;
    file.sync_all().map_err(|error| error.to_string())?;
    progress(total, total);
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

fn write_pak_entry<R: Read>(
    archive: &mut ZipWriter<File>,
    mut input: R,
    review: &PakFileReview,
    index: usize,
    completed: &mut u64,
    total: u64,
    progress: &dyn Fn(u64, u64),
) -> Result<(), String> {
    archive
        .start_file(
            format!("content/paks/{index:03}.pak"),
            SimpleFileOptions::default()
                .compression_method(CompressionMethod::Stored)
                .large_file(true),
        )
        .map_err(|error| error.to_string())?;
    let mut copied = 0_u64;
    let mut hasher = Sha256::new();
    let mut buffer = [0_u8; 256 * 1024];
    loop {
        let count = input.read(&mut buffer).map_err(|error| error.to_string())?;
        if count == 0 {
            break;
        }
        copied = copied
            .checked_add(count as u64)
            .ok_or("PAK entry size overflowed.")?;
        if copied > review.size {
            return Err("A PAK entry changed while it was being wrapped.".into());
        }
        archive
            .write_all(&buffer[..count])
            .map_err(|error| error.to_string())?;
        hasher.update(&buffer[..count]);
        *completed += count as u64;
        progress(*completed, total);
    }
    if copied != review.size || format!("{:x}", hasher.finalize()) != review.sha256 {
        return Err("A PAK entry changed while it was being wrapped.".into());
    }
    Ok(())
}

fn hash_reader<R: Read>(
    mut reader: R,
    expected_size: u64,
    offset: u64,
    total: u64,
    progress: &dyn Fn(u64, u64),
) -> Result<String, String> {
    let mut hasher = Sha256::new();
    let mut size = 0_u64;
    let mut buffer = [0_u8; 256 * 1024];
    loop {
        let count = reader
            .read(&mut buffer)
            .map_err(|error| error.to_string())?;
        if count == 0 {
            break;
        }
        size = size
            .checked_add(count as u64)
            .ok_or("PAK source size overflowed.")?;
        if size > expected_size {
            return Err("A PAK source changed while it was being inspected.".into());
        }
        hasher.update(&buffer[..count]);
        progress(offset + size, total);
    }
    if size != expected_size {
        return Err("A PAK source changed while it was being inspected.".into());
    }
    Ok(format!("{:x}", hasher.finalize()))
}

fn file_stem_title(path: &Path) -> String {
    path.file_stem()
        .and_then(|value| value.to_str())
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or("Imported Unreal PAK")
        .to_owned()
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
    let size = fs::metadata(path).map_err(|error| error.to_string())?.len();
    hash_reader(
        File::open(path).map_err(|error| error.to_string())?,
        size,
        0,
        size,
        &|_, _| {},
    )
}

#[cfg(test)]
mod tests {
    use moogle_mod_package::{ModPackage, PackageLimits};

    use super::*;

    #[test]
    fn wrapper_is_native_verified_and_game_specific() {
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("Example.PAK");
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
    fn zip_bundle_wraps_every_pak_and_ignores_documentation() {
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("bundle.zip");
        let file = File::create(&source).unwrap();
        let mut archive = ZipWriter::new(file);
        archive
            .start_file("first.pak", SimpleFileOptions::default())
            .unwrap();
        archive.write_all(b"first").unwrap();
        archive
            .start_file("nested/second.PAK", SimpleFileOptions::default())
            .unwrap();
        archive.write_all(b"second").unwrap();
        archive
            .start_file("README.txt", SimpleFileOptions::default())
            .unwrap();
        archive.write_all(b"documentation").unwrap();
        archive.finish().unwrap();

        let review = inspect_source(&source, &|_, _| {}).unwrap();
        assert_eq!(review.files.len(), 2);
        let wrapped = wrap_local(
            &source,
            &review.source_sha256,
            KH3_GAME,
            temp.path(),
            &|_, _| {},
        )
        .unwrap();
        let package = ModPackage::open(&wrapped.path, &PackageLimits::default()).unwrap();
        package.verify_all().unwrap();
        assert_eq!(package.manifest().variants[0].operations.len(), 2);
    }

    #[test]
    fn zip_with_legacy_manifest_is_not_reinterpreted_as_a_pak_bundle() {
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("legacy.zip");
        let file = File::create(&source).unwrap();
        let mut archive = ZipWriter::new(file);
        archive
            .start_file("mod.yml", SimpleFileOptions::default())
            .unwrap();
        archive.write_all(b"title: legacy").unwrap();
        archive
            .start_file("payload.pak", SimpleFileOptions::default())
            .unwrap();
        archive.write_all(b"opaque").unwrap();
        archive.finish().unwrap();
        assert!(inspect_source(&source, &|_, _| {}).is_err());
    }

    #[test]
    fn zip_bundle_rejects_duplicate_pak_contents() {
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("duplicate.zip");
        let file = File::create(&source).unwrap();
        let mut archive = ZipWriter::new(file);
        archive
            .start_file("first.pak", SimpleFileOptions::default())
            .unwrap();
        archive.write_all(b"same payload").unwrap();
        archive
            .start_file("nested/second.pak", SimpleFileOptions::default())
            .unwrap();
        archive.write_all(b"same payload").unwrap();
        archive.finish().unwrap();

        assert!(inspect_source(&source, &|_, _| {}).is_err());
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
