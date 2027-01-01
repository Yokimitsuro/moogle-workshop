//! Opens a mod and gives its files.

use moogle_domain::{ContentRef, Digest, VirtualPath};
use sha2::{Digest as ShaDigest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use zip::{CompressionMethod, ZipArchive};

use crate::manifest::{ContentExpectation, validate_manifest};
use crate::reader::PackageReader;
use crate::{MANIFEST_NAME, ModManifest, PackageError, PackageLimits};

#[derive(Debug, Clone, PartialEq, Eq)]
struct EntryMetadata {
    size: u64,
}

/// Inspected package metadata. Content remains inside the archive until streamed.
#[derive(Debug, Clone)]
pub struct ModPackage {
    path: PathBuf,
    manifest: ModManifest,
    entries: BTreeMap<VirtualPath, EntryMetadata>,
    content: BTreeMap<VirtualPath, ContentExpectation>,
    /// Clones share the open file and its parsed directory.
    archive: ZipArchive<PackageReader>,
}

impl ModPackage {
    /// Opens and structurally validates a package without extracting its contents.
    pub fn open(path: impl Into<PathBuf>, limits: &PackageLimits) -> Result<Self, PackageError> {
        let path = path.into();
        let archive_size = std::fs::metadata(&path)?.len();
        if archive_size > limits.max_archive_bytes {
            return Err(PackageError::ArchiveTooLarge {
                actual: archive_size,
                maximum: limits.max_archive_bytes,
            });
        }

        let mut archive = ZipArchive::new(PackageReader::new(File::open(&path)?))?;
        if archive.len() > limits.max_entries {
            return Err(PackageError::TooManyEntries {
                actual: archive.len(),
                maximum: limits.max_entries,
            });
        }

        let entries = inspect_entries(&mut archive, limits)?;
        let manifest_path =
            VirtualPath::new(MANIFEST_NAME).expect("constant manifest path is valid");
        let manifest_entry = entries
            .get(&manifest_path)
            .ok_or(PackageError::MissingManifest)?;
        if manifest_entry.size > limits.max_manifest_bytes {
            return Err(PackageError::ManifestTooLarge {
                actual: manifest_entry.size,
                maximum: limits.max_manifest_bytes,
            });
        }

        let manifest = read_manifest(&mut archive, limits.max_manifest_bytes)?;
        let content = validate_manifest(&manifest, limits)?;
        validate_archive_layout(&entries, &content)?;

        Ok(Self {
            path,
            manifest,
            entries,
            content,
            archive,
        })
    }

    /// Returns parsed package metadata.
    #[must_use]
    pub const fn manifest(&self) -> &ModManifest {
        &self.manifest
    }

    /// Returns the path from which this package was opened.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Verifies every referenced content object by streaming it to an I/O sink.
    pub fn verify_all(&self) -> Result<(), PackageError> {
        self.verify_all_with_progress(&|_, _| {})
    }

    /// Reuses the ZIP directory for all entries; reports verified content objects.
    pub fn verify_all_with_progress(
        &self,
        progress: &dyn Fn(u64, u64),
    ) -> Result<(), PackageError> {
        let mut archive = self.archive.clone();
        let total = self.content.len() as u64;
        progress(0, total);
        let mut completed = 0;
        for (path, expected) in &self.content {
            self.copy_expected_from(&mut archive, path, *expected, &mut std::io::sink())?;
            completed += 1;
            progress(completed, total);
        }
        Ok(())
    }

    /// Reads the files that `is_used` accepts, on several threads. It can be cancelled, also in the
    /// middle of a large file.
    pub fn verify_some(
        &self,
        is_used: &dyn Fn(Digest) -> bool,
        progress: &mut dyn FnMut(u64, u64) -> bool,
    ) -> Result<(), PackageError> {
        struct Sink<'a>(&'a moogle_parallel::Stop);
        impl Write for Sink<'_> {
            fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
                if self.0.requested() {
                    return Err(std::io::Error::other("Package verification cancelled"));
                }
                Ok(bytes.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let mut content = self.content.iter().collect::<Vec<_>>();
        content.retain(|(_, expected)| is_used(expected.digest));
        let total = content.len() as u64;
        moogle_parallel::map(
            &content,
            &mut |completed| progress(completed as u64, total),
            |(path, expected), stop| self.copy_expected(path, **expected, &mut Sink(stop)),
        )
        .map_err(|failure| match failure {
            moogle_parallel::Failure::Task(error) => error,
            moogle_parallel::Failure::Cancelled => {
                std::io::Error::other("Package verification cancelled").into()
            }
        })?;
        Ok(())
    }

    /// The names of all the files, with the pictures and the manifest.
    pub fn files(&self) -> impl ExactSizeIterator<Item = &VirtualPath> {
        self.entries.keys()
    }

    /// Copies one of the `files`. Its digest is not checked.
    pub fn copy_file_to(
        &self,
        file: &VirtualPath,
        writer: &mut dyn Write,
    ) -> Result<(), PackageError> {
        let metadata = self
            .entries
            .get(file)
            .ok_or_else(|| PackageError::MissingContent(file.clone()))?;
        let mut archive = self.archive.clone();
        let entry = archive.by_name(file.as_str())?;
        std::io::copy(&mut entry.take(metadata.size), writer)?;
        Ok(())
    }

    /// Streams one declared content reference into a writer while verifying size and SHA-256.
    pub fn copy_content_to(
        &self,
        content: &ContentRef,
        writer: &mut dyn Write,
    ) -> Result<(), PackageError> {
        if content.package != self.manifest.id {
            return Err(PackageError::WrongPackage {
                expected: self.manifest.id.clone(),
                actual: content.package.clone(),
            });
        }
        let expected = self
            .content
            .get(&content.path)
            .copied()
            .ok_or_else(|| PackageError::UndeclaredContent(content.path.clone()))?;
        if expected.size != content.size || expected.digest != content.digest {
            return Err(PackageError::ContentReferenceMismatch(content.path.clone()));
        }
        self.copy_expected(&content.path, expected, writer)
    }

    fn copy_expected(
        &self,
        path: &VirtualPath,
        expected: ContentExpectation,
        writer: &mut dyn Write,
    ) -> Result<(), PackageError> {
        let mut archive = self.archive.clone();
        self.copy_expected_from(&mut archive, path, expected, writer)
    }

    fn copy_expected_from(
        &self,
        archive: &mut ZipArchive<PackageReader>,
        path: &VirtualPath,
        expected: ContentExpectation,
        writer: &mut dyn Write,
    ) -> Result<(), PackageError> {
        let metadata = self
            .entries
            .get(path)
            .ok_or_else(|| PackageError::MissingContent(path.clone()))?;
        if metadata.size != expected.size {
            return Err(PackageError::ContentSizeMismatch {
                path: path.clone(),
                expected: expected.size,
                actual: metadata.size,
            });
        }

        let mut entry = archive.by_name(path.as_str())?;
        let mut hasher = Sha256::new();
        let mut buffer = [0_u8; 64 * 1024];
        let mut copied = 0_u64;
        loop {
            let count = entry.read(&mut buffer)?;
            if count == 0 {
                break;
            }
            copied = copied
                .checked_add(count as u64)
                .ok_or(PackageError::ContentSizeOverflow)?;
            if copied > expected.size {
                return Err(PackageError::ContentSizeMismatch {
                    path: path.clone(),
                    expected: expected.size,
                    actual: copied,
                });
            }
            hasher.update(&buffer[..count]);
            writer.write_all(&buffer[..count])?;
        }

        if copied != expected.size {
            return Err(PackageError::ContentSizeMismatch {
                path: path.clone(),
                expected: expected.size,
                actual: copied,
            });
        }
        let actual = Digest::new(hasher.finalize().into());
        if actual != expected.digest {
            return Err(PackageError::ContentDigestMismatch {
                path: path.clone(),
                expected: expected.digest,
                actual,
            });
        }
        Ok(())
    }
}

fn inspect_entries(
    archive: &mut ZipArchive<PackageReader>,
    limits: &PackageLimits,
) -> Result<BTreeMap<VirtualPath, EntryMetadata>, PackageError> {
    let mut entries = BTreeMap::new();
    let mut comparable_names = BTreeSet::new();
    let mut total_size = 0_u64;

    for index in 0..archive.len() {
        let entry = archive.by_index(index)?;
        let raw_name = entry.name().to_owned();
        if raw_name.contains('\\') {
            return Err(PackageError::AmbiguousSeparator(raw_name));
        }

        let trimmed_name = raw_name.trim_end_matches('/');
        let path = VirtualPath::new(trimmed_name.to_owned())
            .map_err(|_| PackageError::UnsafeEntryPath(raw_name.clone()))?;
        if !comparable_names.insert(path.as_str().to_lowercase()) {
            return Err(PackageError::DuplicateEntry(path));
        }
        validate_entry_kind(&entry, &path)?;

        if entry.is_dir() {
            if !is_allowed_directory(&path) {
                return Err(PackageError::UnsupportedEntry(path));
            }
            continue;
        }
        if !matches!(
            entry.compression(),
            CompressionMethod::Stored | CompressionMethod::Deflated
        ) {
            return Err(PackageError::UnsupportedCompression {
                path,
                method: format!("{:?}", entry.compression()),
            });
        }
        if entry.size() > limits.max_entry_bytes {
            return Err(PackageError::EntryTooLarge {
                path,
                actual: entry.size(),
                maximum: limits.max_entry_bytes,
            });
        }
        total_size = total_size
            .checked_add(entry.size())
            .ok_or(PackageError::ContentSizeOverflow)?;
        if total_size > limits.max_total_uncompressed_bytes {
            return Err(PackageError::TotalUncompressedTooLarge {
                actual: total_size,
                maximum: limits.max_total_uncompressed_bytes,
            });
        }
        if exceeds_compression_ratio(
            entry.size(),
            entry.compressed_size(),
            limits.max_compression_ratio,
        ) {
            return Err(PackageError::CompressionRatioExceeded {
                path,
                uncompressed: entry.size(),
                compressed: entry.compressed_size(),
                maximum: limits.max_compression_ratio,
            });
        }

        entries.insert(path, EntryMetadata { size: entry.size() });
    }
    Ok(entries)
}

fn validate_entry_kind(
    entry: &zip::read::ZipFile<'_, PackageReader>,
    path: &VirtualPath,
) -> Result<(), PackageError> {
    if let Some(mode) = entry.unix_mode() {
        let kind = mode & 0o170_000;
        if kind != 0 && kind != 0o100_000 && kind != 0o040_000 {
            return Err(PackageError::UnsupportedEntryKind(path.clone()));
        }
    }
    Ok(())
}

fn exceeds_compression_ratio(uncompressed: u64, compressed: u64, maximum: u64) -> bool {
    if uncompressed == 0 {
        return false;
    }
    compressed == 0
        || compressed
            .checked_mul(maximum)
            .is_none_or(|allowed| uncompressed > allowed)
}

fn read_manifest(
    archive: &mut ZipArchive<PackageReader>,
    max_manifest_bytes: u64,
) -> Result<ModManifest, PackageError> {
    let mut entry = archive.by_name(MANIFEST_NAME)?;
    let capacity = usize::try_from(entry.size()).unwrap_or(0);
    let mut bytes = Vec::with_capacity(capacity);
    entry
        .by_ref()
        .take(max_manifest_bytes.saturating_add(1))
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > max_manifest_bytes {
        return Err(PackageError::ManifestTooLarge {
            actual: bytes.len() as u64,
            maximum: max_manifest_bytes,
        });
    }
    let text = String::from_utf8(bytes)?;
    Ok(toml::from_str(&text)?)
}

fn validate_archive_layout(
    entries: &BTreeMap<VirtualPath, EntryMetadata>,
    content: &BTreeMap<VirtualPath, ContentExpectation>,
) -> Result<(), PackageError> {
    for (path, metadata) in entries {
        if path.as_str() == MANIFEST_NAME {
            continue;
        }
        if path.as_str().starts_with("content/") {
            let expected = content
                .get(path)
                .ok_or_else(|| PackageError::UndeclaredContent(path.clone()))?;
            if metadata.size != expected.size {
                return Err(PackageError::ContentSizeMismatch {
                    path: path.clone(),
                    expected: expected.size,
                    actual: metadata.size,
                });
            }
            continue;
        }
        if is_allowed_media(path) {
            continue;
        }
        return Err(PackageError::UnsupportedEntry(path.clone()));
    }

    for path in content.keys() {
        if !entries.contains_key(path) {
            return Err(PackageError::MissingContent(path.clone()));
        }
    }
    Ok(())
}

fn is_allowed_directory(path: &VirtualPath) -> bool {
    matches!(path.as_str(), "content" | "media")
        || path.as_str().starts_with("content/")
        || path.as_str().starts_with("media/")
}

fn is_allowed_media(path: &VirtualPath) -> bool {
    let lower = path.as_str().to_ascii_lowercase();
    lower.starts_with("media/")
        && [".png", ".jpg", ".jpeg", ".webp"]
            .iter()
            .any(|extension| lower.ends_with(extension))
}
