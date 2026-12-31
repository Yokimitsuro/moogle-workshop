//! Writes the `.khmod` file.

use flate2::Compression;
use flate2::write::DeflateEncoder;
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::Path;
use tempfile::NamedTempFile;
use zip::CompressionMethod;
use zip::write::SimpleFileOptions;

use super::sources::{SourceData, Sources};
use crate::error::ImportError;
use crate::prepared::ImportProgress;
use crate::presentation;

/// How much of a large file is compressed to know whether it is worth it.
const SAMPLE: u64 = 1024 * 1024;

/// The videos and other large files that are already compressed are only copied, which is much
/// quicker.
fn options_for(file: &mut File, options: SimpleFileOptions) -> io::Result<SimpleFileOptions> {
    let size = file.metadata()?.len();
    let options = options.large_file(size >= u64::from(u32::MAX));
    if size < 2 * SAMPLE {
        return Ok(options);
    }
    // The start of a file can be different from the rest.
    file.seek(SeekFrom::Start(size / 2))?;
    let mut compressed = DeflateEncoder::new(Vec::new(), Compression::fast());
    io::copy(&mut file.take(SAMPLE), &mut compressed)?;
    let compressed = compressed.finish()?.len() as u64;
    file.rewind()?;
    if compressed * 10 < SAMPLE * 9 {
        return Ok(options);
    }
    Ok(options.compression_method(CompressionMethod::Stored))
}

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
        .compression_method(CompressionMethod::Deflated)
        .unix_permissions(0o644);
    archive.start_file("khmod.toml", options)?;
    archive.write_all(manifest.as_bytes())?;
    let total = sources.files().len() as u64;
    for (done, source) in sources.files().enumerate() {
        progress("packing", done as u64, Some(total));
        match &source.data {
            SourceData::Repository(path) => {
                let mut file = File::open(path)?;
                archive.start_file(&source.package_path, options_for(&mut file, options)?)?;
                io::copy(&mut file, &mut archive)?;
            }
            SourceData::Generated(bytes) => {
                archive.start_file(&source.package_path, options)?;
                archive.write_all(bytes)?;
            }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_becomes_smaller_is_compressed() {
        let method = |contents: &[u8]| {
            let mut file = tempfile::tempfile().unwrap();
            file.write_all(contents).unwrap();
            file.rewind().unwrap();
            let options = SimpleFileOptions::default();
            let options = options.compression_method(CompressionMethod::Deflated);
            let options = options_for(&mut file, options).unwrap();
            let mut archive = zip::ZipWriter::new(io::Cursor::new(Vec::new()));
            archive.start_file("a", options).unwrap();
            assert_eq!(
                io::copy(&mut file, &mut archive).unwrap(),
                contents.len() as u64
            );
            let mut archive = archive.finish_into_readable().unwrap();
            archive.by_index(0).unwrap().compression()
        };
        let mut number = 1_u32;
        let noise = std::iter::repeat_with(|| {
            number ^= number << 13;
            number ^= number >> 17;
            number ^= number << 5;
            number as u8
        });
        let noise: Vec<u8> = noise.take(3 * SAMPLE as usize).collect();
        assert_eq!(method(&noise), CompressionMethod::Stored);
        assert_eq!(method(&vec![7; noise.len()]), CompressionMethod::Deflated);
        assert_eq!(method(&noise[..1000]), CompressionMethod::Deflated);
    }
}
