use moogle_domain::{Digest, InstallPath};
use moogle_transaction::StagedChange;
use sha2::{Digest as _, Sha256};
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use std::time::SystemTime;

use super::install::original_digest;
use super::jobs::Job;
use super::paths::{ASSETS_DIRECTORY, assets_relative, regular_directory};
use super::{InstallMode, Result};

const MAX_ASSET_FILES: usize = 4_000;
pub(super) const MAX_ASSET_BYTES: u64 = 32 * 1024 * 1024 * 1024;
const MAX_DOWNLOAD_ENTRIES: usize = 4_096;

#[derive(Debug)]
pub(super) struct AssetSource {
    path: PathBuf,
    pub(super) relative: String,
    size: u64,
}

#[derive(Debug)]
pub(super) struct ArchiveAssetSource {
    index: usize,
    relative: String,
    size: u64,
}

#[derive(Debug)]
pub(super) enum DownloadedAssets {
    Directory(PathBuf),
    Archive(PathBuf),
}

fn asset_source_root(selected: &Path) -> Result<PathBuf> {
    let selected = regular_directory(selected)?;
    if selected
        .file_name()
        .is_some_and(|name| name.to_string_lossy().eq_ignore_ascii_case("assets"))
    {
        return Ok(selected);
    }
    let nested = selected.join(ASSETS_DIRECTORY);
    if nested.try_exists().map_err(|error| error.to_string())? {
        return regular_directory(&nested);
    }
    Err("Select the downloaded assets folder, or its parent folder".into())
}

pub(super) fn collect_asset_sources(selected: &Path) -> Result<Vec<AssetSource>> {
    let root = asset_source_root(selected)?;
    let mut pending = vec![root.clone()];
    let mut files = Vec::new();
    let mut total = 0_u64;
    while let Some(directory) = pending.pop() {
        for entry in std::fs::read_dir(&directory).map_err(|error| error.to_string())? {
            let entry = entry.map_err(|error| error.to_string())?;
            let metadata = entry.metadata().map_err(|error| error.to_string())?;
            if entry
                .file_type()
                .map_err(|error| error.to_string())?
                .is_symlink()
            {
                return Err("The assets folder cannot contain symbolic links".into());
            }
            let path = entry.path();
            if metadata.is_dir() {
                pending.push(path);
                continue;
            }
            if !metadata.is_file() {
                return Err("The assets folder contains an unsupported filesystem entry".into());
            }
            let canonical = path.canonicalize().map_err(|error| error.to_string())?;
            if !canonical.starts_with(&root) {
                return Err("An asset resolves outside the selected folder".into());
            }
            let relative = canonical
                .strip_prefix(&root)
                .map_err(|error| error.to_string())?
                .to_string_lossy()
                .replace('\\', "/");
            if relative.is_empty() {
                return Err("Invalid empty asset path".into());
            }
            total = total
                .checked_add(metadata.len())
                .ok_or("Assets size overflow")?;
            if total > MAX_ASSET_BYTES {
                return Err("The assets folder exceeds the supported 32 GiB limit".into());
            }
            files.push(AssetSource {
                path: canonical,
                relative,
                size: metadata.len(),
            });
            if files.len() > MAX_ASSET_FILES {
                return Err("The assets folder contains more than 4,000 files and cannot be installed atomically".into());
            }
        }
    }
    if files.is_empty() {
        return Err("The selected assets folder is empty".into());
    }
    files.sort_by(|left, right| left.relative.cmp(&right.relative));
    Ok(files)
}

pub(super) fn downloaded_assets(downloads: &Path) -> Result<DownloadedAssets> {
    let downloads = regular_directory(downloads)?;
    let mut candidates = Vec::new();
    let mut count = 0_usize;
    for entry in std::fs::read_dir(&downloads).map_err(|error| error.to_string())? {
        count += 1;
        if count > MAX_DOWNLOAD_ENTRIES {
            return Err("The Downloads folder contains too many entries to search safely".into());
        }
        let entry = entry.map_err(|error| error.to_string())?;
        let file_type = entry.file_type().map_err(|error| error.to_string())?;
        if file_type.is_symlink() {
            continue;
        }
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
        let candidate = if file_type.is_dir()
            && (name == ASSETS_DIRECTORY || name.contains("melonmix"))
            && asset_source_root(&path).is_ok()
        {
            Some(DownloadedAssets::Directory(path))
        } else if file_type.is_file()
            && path
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("zip"))
            && (name.contains("melonmix") || name.contains("assets"))
        {
            Some(DownloadedAssets::Archive(path))
        } else {
            None
        };
        if let Some(candidate) = candidate {
            let modified = entry
                .metadata()
                .and_then(|metadata| metadata.modified())
                .unwrap_or(SystemTime::UNIX_EPOCH);
            candidates.push((modified, candidate));
        }
    }
    candidates.sort_by_key(|candidate| candidate.0);
    candidates.pop().map(|(_, candidate)| candidate).ok_or_else(|| {
        "No downloaded KHMelonMix assets were found. Download the official folder, leave its ZIP or extracted assets folder in Downloads, and try again".into()
    })
}

fn archive_relative_asset(path: &Path) -> Option<String> {
    let components = path
        .components()
        .map(|component| match component {
            Component::Normal(value) => Some(value.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect::<Option<Vec<_>>>()?;
    let assets = components
        .iter()
        .position(|component| component.eq_ignore_ascii_case(ASSETS_DIRECTORY))?;
    if assets + 1 >= components.len() {
        return None;
    }
    Some(components[assets + 1..].join("/"))
}

pub(super) fn collect_archive_asset_sources(
    archive_path: &Path,
) -> Result<Vec<ArchiveAssetSource>> {
    let file = File::open(archive_path).map_err(|error| error.to_string())?;
    let mut archive = zip::ZipArchive::new(file).map_err(|error| error.to_string())?;
    if archive.len() > MAX_DOWNLOAD_ENTRIES {
        return Err("The downloaded assets archive contains too many entries".into());
    }
    let mut sources = Vec::new();
    let mut paths = BTreeMap::<String, ()>::new();
    let mut total = 0_u64;
    for index in 0..archive.len() {
        let entry = archive.by_index(index).map_err(|error| error.to_string())?;
        if entry.is_dir() {
            continue;
        }
        if entry.unix_mode().is_some_and(|mode| {
            let kind = mode & 0o170000;
            kind != 0 && kind != 0o100000
        }) {
            return Err(
                "The downloaded assets archive contains a symbolic link or special file".into(),
            );
        }
        let enclosed = entry
            .enclosed_name()
            .ok_or("The downloaded assets archive contains an unsafe path")?;
        let Some(relative) = archive_relative_asset(&enclosed) else {
            continue;
        };
        let collision_key = relative.to_ascii_lowercase();
        if paths.insert(collision_key, ()).is_some() {
            return Err("The downloaded assets archive contains duplicate Windows paths".into());
        }
        total = total
            .checked_add(entry.size())
            .ok_or("Assets size overflow")?;
        if total > MAX_ASSET_BYTES {
            return Err("The downloaded assets archive exceeds the supported 32 GiB limit".into());
        }
        sources.push(ArchiveAssetSource {
            index,
            relative,
            size: entry.size(),
        });
        if sources.len() > MAX_ASSET_FILES {
            return Err("The downloaded assets archive contains more than 4,000 files".into());
        }
    }
    if sources.is_empty() {
        return Err("The downloaded ZIP does not contain an assets folder".into());
    }
    sources.sort_by(|left, right| left.relative.cmp(&right.relative));
    Ok(sources)
}

pub(super) fn stage_archive_assets(
    mode: InstallMode,
    root: &Path,
    archive_path: &Path,
    staging: &Path,
    job: &Job,
) -> Result<Vec<StagedChange>> {
    let sources = collect_archive_asset_sources(archive_path)?;
    let total = sources
        .iter()
        .try_fold(0_u64, |sum, source| sum.checked_add(source.size))
        .ok_or("Assets size overflow")?;
    let file = File::open(archive_path).map_err(|error| error.to_string())?;
    let mut archive = zip::ZipArchive::new(file).map_err(|error| error.to_string())?;
    let mut completed = 0_u64;
    let mut changes = Vec::with_capacity(sources.len());
    for source in sources {
        let destination = format!("{}/{}", assets_relative(mode), source.relative);
        let staged_relative = format!("asset-staging/{}", source.relative);
        let staged_path = staging.join(&staged_relative);
        std::fs::create_dir_all(staged_path.parent().ok_or("Invalid asset path")?)
            .map_err(|error| error.to_string())?;
        let mut input = archive
            .by_index(source.index)
            .map_err(|error| error.to_string())?;
        let mut output = File::options()
            .write(true)
            .create_new(true)
            .open(&staged_path)
            .map_err(|error| error.to_string())?;
        let mut hasher = Sha256::new();
        let mut remaining = source.size;
        let mut buffer = [0_u8; 64 * 1024];
        while remaining > 0 {
            if !job.report("staging", completed, total) {
                return Err("KHMelonMix assets installation cancelled".into());
            }
            let limit = usize::try_from(remaining.min(buffer.len() as u64))
                .map_err(|_| "Assets size overflow")?;
            let count = input
                .read(&mut buffer[..limit])
                .map_err(|error| error.to_string())?;
            if count == 0 {
                return Err("The downloaded assets archive ended unexpectedly".into());
            }
            output
                .write_all(&buffer[..count])
                .map_err(|error| error.to_string())?;
            hasher.update(&buffer[..count]);
            remaining -= count as u64;
            completed = completed
                .checked_add(count as u64)
                .ok_or("Assets size overflow")?;
        }
        let mut extra = [0_u8; 1];
        if input.read(&mut extra).map_err(|error| error.to_string())? != 0 {
            return Err("The downloaded assets archive entry exceeds its declared size".into());
        }
        output.sync_all().map_err(|error| error.to_string())?;
        let destination = InstallPath::new(&destination).map_err(|error| error.to_string())?;
        let original_digest = original_digest(root, &destination, MAX_ASSET_BYTES)?;
        changes.push(StagedChange {
            destination,
            staged_path: InstallPath::new(&staged_relative).map_err(|error| error.to_string())?,
            new_digest: Digest::new(hasher.finalize().into()),
            original_digest,
        });
    }
    if !job.report("staging", total, total) {
        return Err("KHMelonMix assets installation cancelled".into());
    }
    Ok(changes)
}

pub(super) fn stage_local_assets(
    mode: InstallMode,
    root: &Path,
    selected: &Path,
    staging: &Path,
    job: &Job,
) -> Result<Vec<StagedChange>> {
    let sources = collect_asset_sources(selected)?;
    let total = sources
        .iter()
        .try_fold(0_u64, |sum, source| sum.checked_add(source.size))
        .ok_or("Assets size overflow")?;
    let mut completed = 0_u64;
    let mut changes = Vec::with_capacity(sources.len());
    for source in sources {
        let destination = format!("{}/{}", assets_relative(mode), source.relative);
        let staged_relative = format!("asset-staging/{}", source.relative);
        let staged_path = staging.join(&staged_relative);
        std::fs::create_dir_all(staged_path.parent().ok_or("Invalid asset path")?)
            .map_err(|error| error.to_string())?;
        let mut input = File::open(&source.path).map_err(|error| error.to_string())?;
        let mut output = File::create(&staged_path).map_err(|error| error.to_string())?;
        let mut hasher = Sha256::new();
        let mut buffer = [0_u8; 64 * 1024];
        loop {
            if !job.report("staging", completed, total) {
                return Err("KHMelonMix assets installation cancelled".into());
            }
            let count = input.read(&mut buffer).map_err(|error| error.to_string())?;
            if count == 0 {
                break;
            }
            output
                .write_all(&buffer[..count])
                .map_err(|error| error.to_string())?;
            hasher.update(&buffer[..count]);
            completed = completed
                .checked_add(count as u64)
                .ok_or("Assets size overflow")?;
        }
        output.sync_all().map_err(|error| error.to_string())?;
        let destination = InstallPath::new(&destination).map_err(|error| error.to_string())?;
        let original_digest = original_digest(root, &destination, MAX_ASSET_BYTES)?;
        changes.push(StagedChange {
            destination,
            staged_path: InstallPath::new(&staged_relative).map_err(|error| error.to_string())?,
            new_digest: Digest::new(hasher.finalize().into()),
            original_digest,
        });
    }
    if !job.report("staging", total, total) {
        return Err("KHMelonMix assets installation cancelled".into());
    }
    Ok(changes)
}
