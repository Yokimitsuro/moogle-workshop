//! Validation and extraction of the pinned official Panacea Windows payload.

use moogle_formats_pe::{DEFAULT_MAX_PE_OFFSET, Machine, PeKind, inspect_pe};
use sha2::{Digest as _, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{Cursor, Read};
use thiserror::Error;

use crate::{Access, CONTRACT_VERSION, Capability, IntegrationDescriptor, IntegrationKind};

pub const VERSION: &str = "release2-1691";
pub const DOWNLOAD: &str =
    "https://github.com/OpenKH/OpenKh/releases/download/release2-1691/openkh.zip";
pub const ARCHIVE_SIZE: usize = 80_524_149;
pub const ARCHIVE_SHA256: &str = "6e88976744a0fba13f605357238e88285e86ce8c092d2434b935d3feb4ac6eb2";

pub const DESCRIPTOR: IntegrationDescriptor = IntegrationDescriptor {
    contract_version: CONTRACT_VERSION,
    id: "panacea",
    name: "Panacea",
    version: VERSION,
    project_url: "https://github.com/OpenKH/OpenKh",
    releases_url: "https://github.com/OpenKH/OpenKh/releases",
    kind: IntegrationKind::ProfileRuntime,
    capabilities: &[Capability::Install, Capability::ProfileRuntime],
    access: &[Access::WriteInstallation, Access::ExecuteNativeCode],
    game_ids: &[
        "kh1-final-mix",
        "re-chain-of-memories",
        "kh2-final-mix",
        "birth-by-sleep-final-mix",
        "dream-drop-distance-hd",
    ],
};

const MAX_ARCHIVE_ENTRIES: usize = 16_384;
const MAX_SELECTED_BYTES: u64 = 32 * 1024 * 1024;
const RUNTIME_SOURCE: &str = "openkh/Apps/OpenKH.Panacea.dll";
pub const RUNTIME_DESTINATION: &str = "DBGHELP.dll";

const FILES: [(&str, &str, u64, &str); 14] = [
    (
        RUNTIME_SOURCE,
        RUNTIME_DESTINATION,
        400_384,
        "ea8eb87b45194927898e3084aecb5f36d3b4c1e2bfd7262b85c11d3e603b52ea",
    ),
    (
        "openkh/Apps/avcodec-vgmstream-59.dll",
        "dependencies/avcodec-vgmstream-59.dll",
        2_450_432,
        "4d6cf54e7b3c26ef06e95bdb515a10d1e1bed3ec1ffd87ec3e5c4fbcd2a883f6",
    ),
    (
        "openkh/Apps/avformat-vgmstream-59.dll",
        "dependencies/avformat-vgmstream-59.dll",
        1_305_600,
        "0dde66ea268cccb67b1aa219c1ce879602b839e561a79a00c8215e2688f1a4b2",
    ),
    (
        "openkh/Apps/avutil-vgmstream-57.dll",
        "dependencies/avutil-vgmstream-57.dll",
        1_792_000,
        "a999856c17cfdce3c22b92b6640a7ada6c4ab4c3c6841a863770b72fa0bc19b4",
    ),
    (
        "openkh/Apps/bass.dll",
        "dependencies/bass.dll",
        257_536,
        "4bbb323f48fa7ea549abd59ecfc30e71b574d20f52e295b7e3ebf19f07f53efe",
    ),
    (
        "openkh/Apps/bass_vgmstream.dll",
        "dependencies/bass_vgmstream.dll",
        2_309_120,
        "1612c3500436302e0fc3c6e9b1f359c8d38f52304c59d2ae0aeadd12207caabc",
    ),
    (
        "openkh/Apps/libatrac9.dll",
        "dependencies/libatrac9.dll",
        308_736,
        "fe82f1ae13a798337e03942c35351997c23caadb5eb0c6b7a2dc2a521ed8b02e",
    ),
    (
        "openkh/Apps/libcelt-0061.dll",
        "dependencies/libcelt-0061.dll",
        110_628,
        "542254723d9100f91cbf18e41c4aff80287c22a9859e9e545c413d984df440ad",
    ),
    (
        "openkh/Apps/libcelt-0110.dll",
        "dependencies/libcelt-0110.dll",
        105_132,
        "bfcc51d865bb3b6a2793381bf535f23ec423feb722b46333fa8556ccdcafa61a",
    ),
    (
        "openkh/Apps/libg719_decode.dll",
        "dependencies/libg719_decode.dll",
        156_160,
        "aad61f205ce1f1b61285f6b37b90a331ec8c6ae2f94f361714dc21a12c236960",
    ),
    (
        "openkh/Apps/libmpg123-0.dll",
        "dependencies/libmpg123-0.dll",
        420_235,
        "db9eb1d91b8eb9f47b0968201dbf6c51a9627e539a78afd9ad5f59c5d18fe4df",
    ),
    (
        "openkh/Apps/libspeex-1.dll",
        "dependencies/libspeex-1.dll",
        129_630,
        "04dbc85fcec6c54671535bf39937a70f2dd040a81ad670a0b84de6ca17b39bff",
    ),
    (
        "openkh/Apps/libvorbis.dll",
        "dependencies/libvorbis.dll",
        287_232,
        "5f330a20b19b3c70dc43eedcc95891e65940fca04a77155c573efcdd4c2ca665",
    ),
    (
        "openkh/Apps/swresample-vgmstream-4.dll",
        "dependencies/swresample-vgmstream-4.dll",
        729_600,
        "688a81d31ef98a9a6143e1075b2f4c5b79bdfa51e7a14d50d662a0e916dac739",
    ),
];

#[derive(Debug, Error)]
pub enum Error {
    #[error("the downloaded Panacea archive does not match the pinned official release")]
    ArchiveMismatch,
    #[error("invalid Panacea archive: {0}")]
    InvalidArchive(String),
    #[error("invalid Panacea runtime: {0}")]
    InvalidRuntime(String),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

/// Exact files selected from the verified upstream release. Destination names
/// are fixed here and cannot be supplied by the renderer or a mod package.
#[derive(Debug)]
pub struct WindowsPayload {
    files: BTreeMap<String, Vec<u8>>,
}

impl WindowsPayload {
    pub fn files(&self) -> impl Iterator<Item = (&str, &[u8])> {
        self.files
            .iter()
            .map(|(name, bytes)| (name.as_str(), bytes.as_slice()))
    }
}

pub fn destinations() -> impl Iterator<Item = &'static str> {
    FILES.iter().map(|(_, destination, _, _)| *destination)
}

pub fn decode_windows_x86_64(archive: &[u8]) -> Result<WindowsPayload, Error> {
    if archive.len() != ARCHIVE_SIZE || format!("{:x}", Sha256::digest(archive)) != ARCHIVE_SHA256 {
        return Err(Error::ArchiveMismatch);
    }
    let expected = FILES
        .iter()
        .map(|entry| (entry.0, *entry))
        .collect::<BTreeMap<_, _>>();
    let mut zip = zip::ZipArchive::new(Cursor::new(archive))
        .map_err(|error| Error::InvalidArchive(error.to_string()))?;
    if zip.is_empty() || zip.len() > MAX_ARCHIVE_ENTRIES {
        return Err(Error::InvalidArchive("unsupported entry count".into()));
    }
    let mut selected = BTreeMap::new();
    let mut seen = BTreeSet::new();
    let mut selected_bytes = 0_u64;
    for index in 0..zip.len() {
        let mut entry = zip
            .by_index(index)
            .map_err(|error| Error::InvalidArchive(error.to_string()))?;
        let enclosed = entry
            .enclosed_name()
            .ok_or_else(|| Error::InvalidArchive("unsafe entry path".into()))?;
        let source = enclosed.to_string_lossy().replace('\\', "/");
        let Some((_, destination, size, digest)) = expected.get(source.as_str()) else {
            continue;
        };
        if entry.is_dir() || entry.size() != *size || !seen.insert(source.clone()) {
            return Err(Error::InvalidArchive(format!("invalid entry '{source}'")));
        }
        selected_bytes = selected_bytes
            .checked_add(*size)
            .ok_or_else(|| Error::InvalidArchive("selected size overflow".into()))?;
        if selected_bytes > MAX_SELECTED_BYTES {
            return Err(Error::InvalidArchive("selected files are too large".into()));
        }
        let mut bytes = Vec::with_capacity((*size).try_into().unwrap_or(0));
        (&mut entry)
            .take(size.saturating_add(1))
            .read_to_end(&mut bytes)?;
        if bytes.len() as u64 != *size || format!("{:x}", Sha256::digest(&bytes)) != *digest {
            return Err(Error::InvalidArchive(format!(
                "entry '{source}' does not match the pinned release"
            )));
        }
        selected.insert((*destination).to_owned(), bytes);
    }
    if selected.len() != FILES.len() {
        return Err(Error::InvalidArchive(
            "one or more required files are missing".into(),
        ));
    }
    let runtime = selected
        .get(RUNTIME_DESTINATION)
        .ok_or_else(|| Error::InvalidArchive("runtime is missing".into()))?;
    let header = inspect_pe(&mut Cursor::new(runtime), DEFAULT_MAX_PE_OFFSET)
        .map_err(|error| Error::InvalidRuntime(error.to_string()))?;
    if header.machine != Machine::Amd64 || header.kind != PeKind::Pe32Plus || !header.is_dll() {
        return Err(Error::InvalidRuntime(
            "unexpected executable architecture".into(),
        ));
    }
    Ok(WindowsPayload { files: selected })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn destinations_are_unique_relative_files() {
        let destinations = destinations().collect::<Vec<_>>();
        assert_eq!(destinations.len(), FILES.len());
        assert_eq!(
            destinations.iter().copied().collect::<BTreeSet<_>>().len(),
            FILES.len()
        );
        assert!(destinations.iter().all(|path| {
            !path.starts_with(['/', '\\']) && !path.split(['/', '\\']).any(|part| part == "..")
        }));
    }

    #[test]
    fn rejects_unpinned_archives_before_zip_parsing() {
        assert!(matches!(
            decode_windows_x86_64(b"not the release"),
            Err(Error::ArchiveMismatch)
        ));
    }
}
