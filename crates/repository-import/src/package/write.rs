//! Writes the `.khmod` file.

use std::fs::File;
use std::io::{self, Write};
use std::path::Path;
use tempfile::NamedTempFile;
use zip::write::SimpleFileOptions;

use super::sources::{SourceData, Sources};
use crate::error::ImportError;
use crate::prepared::ImportProgress;
use crate::presentation;

/// The file appears in its place only when it is complete.
pub(super) fn write_package(
    root: &Path,
    manifest: &str,
    sources: &Sources,
    declared_logo: Option<&str>,
    output: &Path,
    progress: ImportProgress<'_>,
) -> Result<(), ImportError> {
    let directory = output.parent().unwrap_or(Path::new("."));
    let mut archive = zip::ZipWriter::new(NamedTempFile::new_in(directory)?);
    let options = SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .unix_permissions(0o644);
    archive.start_file("khmod.toml", options)?;
    archive.write_all(manifest.as_bytes())?;
    let total = sources.files().len() as u64;
    for (done, source) in sources.files().enumerate() {
        progress("packing", done as u64, Some(total));
        archive.start_file(&source.package_path, options)?;
        match &source.data {
            SourceData::Repository(path) => {
                io::copy(&mut File::open(path)?, &mut archive)?;
            }
            SourceData::Generated(bytes) => archive.write_all(bytes)?,
        }
    }
    for (name, bytes) in presentation::read_media(root, declared_logo).files {
        archive.start_file(name, options)?;
        archive.write_all(&bytes)?;
    }
    let temporary = archive.finish()?;
    temporary.as_file().sync_all()?;
    temporary
        .persist(output)
        .map_err(|error| ImportError::Io(error.error))?;
    progress("packing", total, Some(total));
    Ok(())
}
