//! Mods that come as a ZIP file.

use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Component, Path};
use tempfile::Builder as TempBuilder;
use url::Url;
use zip::read::ZipFile;
use zip::{CompressionMethod, ZipArchive};

use crate::error::ImportError;
use crate::files::repository_path;
use crate::identity::ARCHIVE_HOST;
use crate::limits::{
    COMPRESSION_RATIO_GRACE, MAX_ARCHIVE_BYTES, MAX_ARCHIVE_ENTRIES, MAX_COMPRESSION_RATIO,
    MAX_SOURCE_BYTES, MAX_TOTAL_BYTES,
};
use crate::ports;
use crate::prepared::{ImportProgress, PreparedRepository};
use crate::review::prepare_checkout;

/// Extracts a ZIP into a temporary folder and reviews its `mod.yml`.
pub fn inspect_legacy_archive_with_progress(
    input: &Path,
    staging_dir: &Path,
    progress: ImportProgress<'_>,
) -> Result<PreparedRepository, ImportError> {
    progress("reading-archive", 0, None);
    let path_metadata = fs::symlink_metadata(input)?;
    if path_metadata.file_type().is_symlink() {
        return Err(ImportError::InvalidArchiveFile);
    }
    let mut source = File::open(input)?;
    let metadata = source.metadata()?;
    if !metadata.is_file() {
        return Err(ImportError::InvalidArchiveFile);
    }
    if metadata.len() > MAX_ARCHIVE_BYTES {
        return Err(ImportError::ArchiveTooLarge);
    }
    let digest = hash_archive(&mut source)?;
    source.seek(SeekFrom::Start(0))?;
    fs::create_dir_all(staging_dir)?;
    let checkout = TempBuilder::new()
        .prefix("legacy-archive-")
        .tempdir_in(staging_dir)?;
    // A mod without a name of its own has the one of its file.
    let name = input.file_stem().and_then(|name| name.to_str());
    extract_legacy_archive(source, name, checkout.path(), progress)?;
    let url = Url::parse(&format!("https://{ARCHIVE_HOST}/{digest}"))
        .map_err(|error| ImportError::InvalidUrl(error.to_string()))?;
    prepare_checkout(checkout, url, digest, progress)
}

fn hash_archive(file: &mut File) -> Result<String, ImportError> {
    let mut hasher = Sha256::new();
    let mut total = 0_u64;
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        total = total
            .checked_add(read as u64)
            .ok_or(ImportError::ArchiveTooLarge)?;
        if total > MAX_ARCHIVE_BYTES {
            return Err(ImportError::ArchiveTooLarge);
        }
        hasher.update(&buffer[..read]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

pub(crate) fn normalized_archive_name(name: &str) -> Result<String, ImportError> {
    if name.is_empty() || name.contains(['\\', '\0']) {
        return Err(ImportError::UnsafeArchiveEntry(name.to_owned()));
    }
    let name_without_directory_marker = name.strip_suffix('/').unwrap_or(name);
    if name_without_directory_marker.is_empty()
        || name_without_directory_marker.starts_with('/')
        || name_without_directory_marker.contains("//")
    {
        return Err(ImportError::UnsafeArchiveEntry(name.to_owned()));
    }
    let mut parts = Vec::new();
    for component in Path::new(name_without_directory_marker).components() {
        match component {
            Component::Normal(part) => {
                let part = part
                    .to_str()
                    .ok_or_else(|| ImportError::UnsafeArchiveEntry(name.to_owned()))?;
                if unsafe_windows_archive_component(part) {
                    return Err(ImportError::UnsafeArchiveEntry(name.to_owned()));
                }
                parts.push(part);
            }
            _ => return Err(ImportError::UnsafeArchiveEntry(name.to_owned())),
        }
    }
    if parts.is_empty() {
        return Err(ImportError::UnsafeArchiveEntry(name.to_owned()));
    }
    Ok(parts.join("/"))
}

fn unsafe_windows_archive_component(part: &str) -> bool {
    if part.is_empty()
        || part == "."
        || part == ".."
        || part.ends_with(['.', ' '])
        || part.chars().any(|character| {
            character < ' ' || matches!(character, '<' | '>' | ':' | '"' | '|' | '?' | '*')
        })
    {
        return true;
    }
    let stem = part.split('.').next().unwrap_or(part).to_ascii_uppercase();
    matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || stem.strip_prefix("COM").is_some_and(|suffix| {
            matches!(suffix, "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9")
        })
        || stem.strip_prefix("LPT").is_some_and(|suffix| {
            matches!(suffix, "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9")
        })
}

fn supported_archive_mode(mode: Option<u32>, directory: bool) -> bool {
    let Some(kind) = mode.map(|value| value & 0o170000) else {
        return true;
    };
    kind == 0 || (directory && kind == 0o040000) || (!directory && kind == 0o100000)
}

/// Extracts a mod. Its `mod.yml` must be at the root or inside one folder.
fn extract_legacy_archive(
    input: File,
    name: Option<&str>,
    destination: &Path,
    progress: ImportProgress<'_>,
) -> Result<(), ImportError> {
    let mut archive = zip::ZipArchive::new(input)?;
    let entries = checked_entries(&mut archive)?;
    let (folder, destination) = match mod_folder(&entries)? {
        Some(folder) => (folder, destination.to_owned()),
        None => ("", destination.join(port_folder(&entries, name)?)),
    };
    let total = entries.len() as u64;
    progress("extracting", 0, Some(total));
    for (index, (name, is_folder)) in entries.iter().enumerate() {
        let path = name
            .strip_prefix(folder)
            .ok_or(ImportError::InvalidArchiveLayout)?
            .trim_start_matches('/');
        let path = if path.eq_ignore_ascii_case("mod.yml") {
            "mod.yml"
        } else {
            path
        };
        let output = repository_path(&destination, path);
        if *is_folder || path.is_empty() {
            fs::create_dir_all(&output)?;
        } else {
            extract_file(archive.by_index(index)?, name, &output)?;
        }
        progress("extracting", index as u64 + 1, Some(total));
    }
    Ok(())
}

/// The name of every entry and whether it is a folder. Fails when any of them is
/// unsafe or too large, before anything is written.
fn checked_entries(archive: &mut ZipArchive<File>) -> Result<Vec<(String, bool)>, ImportError> {
    if archive.is_empty() || archive.len() > MAX_ARCHIVE_ENTRIES {
        return Err(ImportError::TooLarge);
    }
    let mut entries = Vec::with_capacity(archive.len());
    let mut unique = BTreeSet::new();
    let mut total_size = 0_u64;
    for index in 0..archive.len() {
        let entry = archive.by_index(index)?;
        let name = normalized_archive_name(entry.name())?;
        if !unique.insert(name.to_lowercase()) {
            return Err(ImportError::ArchivePathCollision(name));
        }
        if entry.encrypted()
            || !matches!(
                entry.compression(),
                CompressionMethod::Stored | CompressionMethod::Deflated
            )
            || !supported_archive_mode(entry.unix_mode(), entry.is_dir())
        {
            return Err(ImportError::UnsafeArchiveEntry(name));
        }
        let largest = entry
            .compressed_size()
            .saturating_mul(MAX_COMPRESSION_RATIO)
            .saturating_add(COMPRESSION_RATIO_GRACE);
        total_size = total_size.saturating_add(entry.size());
        if entry.size() > MAX_SOURCE_BYTES || entry.size() > largest || total_size > MAX_TOTAL_BYTES
        {
            return Err(ImportError::TooLarge);
        }
        entries.push((name, entry.is_dir()));
    }
    Ok(entries)
}

/// Where to extract a mod of the PC ports, which has no `mod.yml`. The name of its folder is the
/// name of the mod.
fn port_folder(entries: &[(String, bool)], name: Option<&str>) -> Result<String, ImportError> {
    let files = entries.iter().filter(|(_, is_folder)| !is_folder);
    let files = files.map(|(name, _)| name).collect::<Vec<_>>();
    let layout = ports::find(&files)?.ok_or(ImportError::InvalidArchiveLayout)?;
    let has_name = !layout.folder.is_empty();
    let name = name.filter(|name| {
        !has_name && !name.starts_with('.') && normalized_archive_name(name).is_ok()
    });
    Ok(name.unwrap_or_default().to_owned())
}

/// The folder that has everything, or an empty text when there is none. `None` when there is no
/// `mod.yml`.
fn mod_folder(entries: &[(String, bool)]) -> Result<Option<&str>, ImportError> {
    let mut manifests = entries.iter().filter_map(|(name, is_folder)| {
        let (folder, file) = name.rsplit_once('/').unwrap_or(("", name));
        (!is_folder && file.eq_ignore_ascii_case("mod.yml")).then_some(folder)
    });
    let folder = match (manifests.next(), manifests.next()) {
        (Some(folder), None) => folder,
        (None, _) => return Ok(None),
        _ => return Err(ImportError::InvalidArchiveLayout),
    };
    let inside = |name: &str| {
        name.strip_prefix(folder)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
    };
    if folder.contains('/') || (!folder.is_empty() && !entries.iter().all(|(name, _)| inside(name)))
    {
        return Err(ImportError::InvalidArchiveLayout);
    }
    Ok(Some(folder))
}

fn extract_file(
    mut entry: ZipFile<'_, File>,
    name: &str,
    output: &Path,
) -> Result<(), ImportError> {
    if let Some(parent) = output.parent() {
        fs::create_dir_all(parent)?;
    }
    let expected = entry.size();
    let mut file = File::create_new(output)?;
    let written = io::copy(
        &mut entry.by_ref().take(expected.saturating_add(1)),
        &mut file,
    )?;
    if written != expected {
        return Err(ImportError::UnsafeArchiveEntry(name.to_owned()));
    }
    file.sync_all()?;
    Ok(())
}
