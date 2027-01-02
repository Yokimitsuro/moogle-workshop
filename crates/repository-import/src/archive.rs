//! Mods that come as a ZIP file.

use moogle_source_download::{GitHub, ReleaseFile};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom};
use std::ops::Range;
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
use crate::seed;

/// What the list of a ZIP says of a file or a folder.
pub(crate) struct Entry {
    pub name: String,
    pub is_folder: bool,
    pub index: usize,
    pub size: u64,
    pub compressed_size: u64,
    /// The files outside a ZIP do not have it.
    pub crc32: Option<u32>,
    /// Its first byte in the ZIP.
    pub start: u64,
}

impl Entry {
    /// A file that is not in a ZIP.
    pub fn whole(file: &ReleaseFile) -> Self {
        Self {
            name: file.name.clone(),
            is_folder: false,
            index: 0,
            size: file.size,
            compressed_size: file.size,
            crc32: None,
            start: 0,
        }
    }

    /// The bytes that it takes in the ZIP. What goes before its contents can be a little longer.
    pub fn place(&self) -> Range<u64> {
        const MAX_START: u64 = 4 * 1024;
        let size = self.compressed_size.saturating_add(MAX_START);
        self.start..self.start.saturating_add(size)
    }

    /// Whether both can have the same contents.
    pub fn is_like(&self, other: &Self) -> bool {
        let same_checksum = match (self.crc32, other.crc32) {
            (Some(one), Some(other)) => one == other,
            _ => true,
        };
        !self.is_folder && self.size == other.size && same_checksum
    }
}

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
    fs::create_dir_all(staging_dir)?;
    if let Some(seed) = seed::find_inside(&source, staging_dir)? {
        source = seed;
    }
    source.seek(SeekFrom::Start(0))?;
    let digest = hash_archive(&mut source)?;
    source.seek(SeekFrom::Start(0))?;
    let checkout = TempBuilder::new()
        .prefix("legacy-archive-")
        .tempdir_in(staging_dir)?;
    // A mod without a name of its own has the one of its file.
    let name = input.file_stem().and_then(|name| name.to_str());
    extract_legacy_archive(source, name, checkout.path(), progress)?;
    let url = Url::parse(&format!("https://{ARCHIVE_HOST}/{digest}"))
        .map_err(|error| ImportError::InvalidUrl(error.to_string()))?;
    prepare_checkout(checkout, url, digest, &GitHub::default(), progress)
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
                if !moogle_domain::is_portable_name(part) {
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
    for (index, entry) in entries.iter().enumerate() {
        let path = entry
            .name
            .strip_prefix(folder)
            .ok_or(ImportError::InvalidArchiveLayout)?
            .trim_start_matches('/');
        let path = if path.eq_ignore_ascii_case("mod.yml") {
            "mod.yml"
        } else {
            path
        };
        let output = repository_path(&destination, path);
        if entry.is_folder || path.is_empty() {
            fs::create_dir_all(&output)?;
        } else {
            extract_file(archive.by_index(index)?, &entry.name, &output)?;
        }
        progress("extracting", index as u64 + 1, Some(total));
    }
    Ok(())
}

/// Everything that a ZIP has. Fails when anything is unsafe or too large, before it is written.
pub(crate) fn checked_entries(
    archive: &mut ZipArchive<impl Read + Seek>,
) -> Result<Vec<Entry>, ImportError> {
    if archive.is_empty() || archive.len() > MAX_ARCHIVE_ENTRIES {
        return Err(ImportError::TooLarge);
    }
    let mut entries = Vec::with_capacity(archive.len());
    let mut unique = BTreeSet::new();
    let mut total_size = 0_u64;
    for index in 0..archive.len() {
        // What the files have inside is not read here.
        let entry = archive.by_index_raw(index)?;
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
        entries.push(Entry {
            name,
            is_folder: entry.is_dir(),
            index,
            size: entry.size(),
            compressed_size: entry.compressed_size(),
            crc32: Some(entry.crc32()),
            start: entry.header_start(),
        });
    }
    Ok(entries)
}

/// Where to extract a mod of the PC ports, which has no `mod.yml`. The name of its folder is the
/// name of the mod.
fn port_folder(entries: &[Entry], name: Option<&str>) -> Result<String, ImportError> {
    let files = entries.iter().filter(|entry| !entry.is_folder);
    let files = files.map(|entry| &entry.name).collect::<Vec<_>>();
    let layout = ports::find(&files)?.ok_or(ImportError::InvalidArchiveLayout)?;
    let has_name = !layout.folder.is_empty();
    let name = name.filter(|name| {
        !has_name && !name.starts_with('.') && normalized_archive_name(name).is_ok()
    });
    Ok(name.unwrap_or_default().to_owned())
}

/// The folder that has everything, or an empty text when there is none. `None` when there is no
/// `mod.yml`.
fn mod_folder(entries: &[Entry]) -> Result<Option<&str>, ImportError> {
    let mut manifests = entries.iter().filter_map(|entry| {
        let (folder, file) = entry.name.rsplit_once('/').unwrap_or(("", &entry.name));
        (!entry.is_folder && file.eq_ignore_ascii_case("mod.yml")).then_some(folder)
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
    if folder.contains('/')
        || (!folder.is_empty() && !entries.iter().all(|entry| inside(&entry.name)))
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
