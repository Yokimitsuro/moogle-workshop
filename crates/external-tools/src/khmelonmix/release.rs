//! Checks a downloaded release and takes its files out.

use std::collections::BTreeMap;

use super::Error;
use super::builds::{Build, COLLECTION_LAUNCHER_NAME, Format};
use crate::archive::{
    Files, Limits, Selection, check_linux_app_image, check_mac_program, check_windows_x86_64,
    read_files, sha256,
};

pub(super) const LIMITS: Limits = Limits {
    entries: 128,
    file_bytes: 512 * 1024 * 1024,
    total_bytes: 1024 * 1024 * 1024,
};

/// All the files of a release.
#[derive(Debug)]
pub struct Payload {
    program: &'static str,
    files: Files,
}

impl Payload {
    /// The program that opens the games.
    #[must_use]
    pub fn program(&self) -> &[u8] {
        self.file(self.program)
            .expect("a checked release always has its program")
    }

    #[must_use]
    pub fn file(&self, name: &str) -> Option<&[u8]> {
        self.files.get(name).map(Vec::as_slice)
    }

    pub fn files(&self) -> impl Iterator<Item = (&str, &[u8])> {
        self.files
            .iter()
            .map(|(name, bytes)| (name.as_str(), bytes.as_slice()))
    }
}

/// Reads the ZIP of a version. GitHub says the size and digest of the new ones.
pub fn decode(
    build: &'static Build,
    archive: &[u8],
    expected_size: usize,
    expected_sha256: &str,
) -> Result<Payload, Error> {
    let digest = sha256(archive);
    if archive.len() != expected_size || digest != expected_sha256 {
        return Err(Error::ArchiveMismatch);
    }
    if digest != build.archive_sha256 {
        return payload(build, read_files(archive, &LIMITS, &Selection::All)?);
    }
    let mut sizes = BTreeMap::from([(build.program, build.program_size)]);
    sizes.extend(build.others.iter().copied());
    let payload = payload(
        build,
        read_files(archive, &LIMITS, &Selection::Exactly(&sizes))?,
    )?;
    if sha256(payload.program()) != build.program_sha256 {
        return Err(Error::InvalidExecutable("digest or size mismatch".into()));
    }
    Ok(payload)
}

fn payload(build: &'static Build, files: Files) -> Result<Payload, Error> {
    let program = files
        .get(build.program)
        .ok_or_else(|| Error::InvalidArchive(format!("missing {}", build.program)))?;
    match build.format {
        Format::WindowsProgram => check_windows_x86_64(program, |header| header.is_program()),
        Format::AppImage => check_linux_app_image(program),
        Format::MacProgram => check_mac_program(program),
    }
    .map_err(Error::InvalidExecutable)?;
    let has_launcher = files.contains_key(COLLECTION_LAUNCHER_NAME);
    if !has_launcher && build.format != Format::MacProgram {
        return Err(Error::InvalidArchive("missing collection launcher".into()));
    }
    Ok(Payload {
        program: build.program,
        files,
    })
}
