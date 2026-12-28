//! A ZIP with one or more PAK files.

use std::collections::BTreeSet;
use std::fs::{self, File};
use std::path::Path;
use zip::ZipArchive;

use super::{MAX_PAK_BYTES, PakFileReview, PakSourceReview, file_stem_title};
use crate::imports::unreal_pak::hash::hash_reader;

const MAX_TOTAL_PAK_BYTES: u64 = 16 * 1024 * 1024 * 1024;
const MAX_PAK_FILES: usize = 256;
const MAX_COMPRESSION_RATIO: u64 = 200;

struct PakList {
    /// Path in the ZIP and size.
    files: Vec<(String, u64)>,
    total: u64,
}

pub(super) fn inspect(
    source: &Path,
    progress: &dyn Fn(u64, u64),
) -> Result<PakSourceReview, String> {
    let source_size = fs::metadata(source)
        .map_err(|error| error.to_string())?
        .len();
    let mut archive = ZipArchive::new(File::open(source).map_err(|error| error.to_string())?)
        .map_err(|error| format!("Invalid ZIP archive: {error}"))?;
    let paks = list_paks(&mut archive)?;
    let total_work = source_size
        .checked_add(paks.total)
        .ok_or("The PAK inspection size overflowed.")?;
    let source_sha256 = hash_reader(
        File::open(source).map_err(|error| error.to_string())?,
        source_size,
        0,
        total_work,
        progress,
    )?;
    let mut completed = source_size;
    let mut files = Vec::with_capacity(paks.files.len());
    let mut hashes = BTreeSet::new();
    for (archive_path, size) in paks.files {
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

/// Lists the PAK files. Other files are ignored, but every path must be safe.
fn list_paks(archive: &mut ZipArchive<File>) -> Result<PakList, String> {
    let mut files = Vec::new();
    let mut names = BTreeSet::new();
    let mut total = 0_u64;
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
        if files.len() >= MAX_PAK_FILES {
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
        total = total
            .checked_add(entry.size())
            .ok_or("The total PAK size overflowed.")?;
        if total > MAX_TOTAL_PAK_BYTES {
            return Err("The PAK bundle exceeds the safe total size limit.".into());
        }
        if !names.insert(archive_path.to_ascii_lowercase()) {
            return Err("The ZIP contains duplicate PAK paths.".into());
        }
        files.push((archive_path, entry.size()));
    }
    if contains_legacy_manifest {
        return Err(
            "This ZIP contains mod.yml and must be imported as a legacy mod archive.".into(),
        );
    }
    if files.is_empty() {
        return Err("The ZIP does not contain any PAK files.".into());
    }
    Ok(PakList { files, total })
}
