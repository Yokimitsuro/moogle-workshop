//! What a file contains, before it is imported.

use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::path::Path;

use super::hash::hash_reader;

mod bundle;

const MAX_SOURCE_BYTES: u64 = 8 * 1024 * 1024 * 1024;
const MAX_PAK_BYTES: u64 = 8 * 1024 * 1024 * 1024;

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
        "zip" => bundle::inspect(source, progress),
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

fn file_stem_title(path: &Path) -> String {
    path.file_stem()
        .and_then(|value| value.to_str())
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or("Imported Unreal PAK")
        .to_owned()
}
