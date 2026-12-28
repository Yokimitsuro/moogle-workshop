//! Saves PAK files in a mod of our format.

use sha2::{Digest as _, Sha256};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use super::hash::hash_file;
use super::manifest::{game_tag, manifest, pak_path};
use super::review::{PakFileReview, PakSourceReview, inspect_source};

pub struct WrappedPak {
    pub path: PathBuf,
    pub sha256: String,
    pub size: u64,
}

pub fn wrap(
    source: &Path,
    source_sha256: &str,
    source_size: u64,
    url: &str,
    game: &str,
    directory: &Path,
    progress: &dyn Fn(u64, u64),
) -> Result<WrappedPak, String> {
    let mut review = inspect_source(source, &|_, _| {})?;
    if review.source_sha256 != source_sha256 || review.source_size != source_size {
        return Err("Downloaded PAK identity is invalid.".into());
    }
    review.title = display_name(url);
    wrap_reviewed_source(source, &review, game, directory, progress)
}

pub fn wrap_local(
    source: &Path,
    expected_sha256: &str,
    game: &str,
    directory: &Path,
    progress: &dyn Fn(u64, u64),
) -> Result<WrappedPak, String> {
    let review = inspect_source(source, &|_, _| {})?;
    if review.source_sha256 != expected_sha256 {
        return Err("The selected PAK source changed after it was reviewed.".into());
    }
    wrap_reviewed_source(source, &review, game, directory, progress)
}

fn wrap_reviewed_source(
    source: &Path,
    review: &PakSourceReview,
    game: &str,
    directory: &Path,
    progress: &dyn Fn(u64, u64),
) -> Result<WrappedPak, String> {
    let manifest = manifest(review, game)?;
    let name = format!("{}-{}.khmod", review.source_sha256, game_tag(game)?);
    let output = directory.join(name);
    let total = review.files.iter().try_fold(0_u64, |total, file| {
        total.checked_add(file.size).ok_or("PAK size overflow")
    })?;
    let file = File::create_new(&output).map_err(|error| error.to_string())?;
    let mut archive = ZipWriter::new(file);
    archive
        .start_file(
            "khmod.toml",
            SimpleFileOptions::default().compression_method(CompressionMethod::Deflated),
        )
        .map_err(|error| error.to_string())?;
    archive
        .write_all(manifest.as_bytes())
        .map_err(|error| error.to_string())?;
    let mut writer = PakWriter {
        archive,
        completed: 0,
        total,
        progress,
    };
    writer.add_all(source, review)?;
    let file = writer.archive.finish().map_err(|error| error.to_string())?;
    file.sync_all().map_err(|error| error.to_string())?;
    progress(total, total);
    let size = fs::metadata(&output)
        .map_err(|error| error.to_string())?
        .len();
    let sha256 = hash_file(&output)?;
    Ok(WrappedPak {
        path: output,
        sha256,
        size,
    })
}

struct PakWriter<'a> {
    archive: ZipWriter<File>,
    completed: u64,
    total: u64,
    progress: &'a dyn Fn(u64, u64),
}

impl PakWriter<'_> {
    /// Copies a PAK, which must be the one that was reviewed.
    fn add(
        &mut self,
        mut input: impl Read,
        review: &PakFileReview,
        index: usize,
    ) -> Result<(), String> {
        self.archive
            .start_file(
                pak_path(index),
                SimpleFileOptions::default()
                    .compression_method(CompressionMethod::Stored)
                    .large_file(true),
            )
            .map_err(|error| error.to_string())?;
        let mut copied = 0_u64;
        let mut hasher = Sha256::new();
        let mut buffer = [0_u8; 256 * 1024];
        loop {
            let count = input.read(&mut buffer).map_err(|error| error.to_string())?;
            if count == 0 {
                break;
            }
            copied = copied
                .checked_add(count as u64)
                .ok_or("PAK entry size overflowed.")?;
            if copied > review.size {
                return Err("A PAK entry changed while it was being wrapped.".into());
            }
            self.archive
                .write_all(&buffer[..count])
                .map_err(|error| error.to_string())?;
            hasher.update(&buffer[..count]);
            self.completed += count as u64;
            (self.progress)(self.completed, self.total);
        }
        if copied != review.size || format!("{:x}", hasher.finalize()) != review.sha256 {
            return Err("A PAK entry changed while it was being wrapped.".into());
        }
        Ok(())
    }

    fn add_all(&mut self, source: &Path, review: &PakSourceReview) -> Result<(), String> {
        let file = File::open(source).map_err(|error| error.to_string())?;
        if source
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("pak"))
        {
            return self.add(file, &review.files[0], 0);
        }
        let mut bundle = ZipArchive::new(file).map_err(|error| error.to_string())?;
        for (index, file) in review.files.iter().enumerate() {
            let entry = bundle
                .by_name(&file.archive_path)
                .map_err(|error| error.to_string())?;
            self.add(entry, file, index)?;
        }
        Ok(())
    }
}

/// The name of the file in the address, without the extension.
fn display_name(url: &str) -> String {
    reqwest::Url::parse(url)
        .ok()
        .and_then(|url| {
            url.path_segments()?
                .next_back()
                .filter(|name| !name.is_empty())
                .map(|name| {
                    if name.to_ascii_lowercase().ends_with(".pak") {
                        name[..name.len() - 4].to_owned()
                    } else {
                        name.to_owned()
                    }
                })
        })
        .filter(|name| !name.trim().is_empty())
        .unwrap_or_else(|| "Imported Unreal PAK".into())
}
