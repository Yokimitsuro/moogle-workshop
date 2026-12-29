//! Writes the `.khmod` file.

use moogle_adapter_unreal_pak::TARGET_PREFIX;
use moogle_mod_package::{MANIFEST_NAME, ModPackage, PackageLimits};
use moogle_repository_import::port_install_path;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;
use tempfile::NamedTempFile;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use crate::Progress;
use crate::details::{About, ModDetails};
use crate::error::{Error, Result};
use crate::game::{self, Game, GameFiles, Kind};
use crate::icon;
use crate::place::{ModFile, Placed};
use crate::review::{FolderReview, describe, read};

const MAX_TOTAL: u64 = 16 * 1024 * 1024 * 1024;

#[derive(Serialize)]
struct Manifest {
    format_version: u32,
    id: String,
    name: String,
    version: String,
    authors: [String; 1],
    #[serde(skip_serializing_if = "Option::is_none")]
    description: Option<String>,
    variants: [Variant; 1],
}

#[derive(Serialize)]
struct Variant {
    id: &'static str,
    games: [&'static str; 1],
    editions: [&'static str; 1],
    operations: Vec<Operation>,
}

#[derive(Serialize)]
struct Operation {
    kind: &'static str,
    target: Target,
    source: String,
    size: u64,
    sha256: String,
}

#[derive(Serialize)]
struct Target {
    path: String,
}

/// Makes a mod with the files that the folder has now, and saves it in `output`.
///
/// The file appears in its place only when it is complete, and it replaces the one that was there.
pub fn create(
    root: &Path,
    game: &str,
    installed: Option<&dyn GameFiles>,
    details: &ModDetails,
    output: &Path,
    progress: Progress<'_>,
) -> Result<FolderReview> {
    let game = game::find(game)?;
    let about = details.check(game.id)?;
    let picture = details.icon.as_deref().map(icon::read).transpose()?;
    let placed = read(root, &game, installed, progress)?;
    if placed.files.is_empty() {
        return Err(Error::NoFiles);
    }
    let folder = output.parent().ok_or(Error::NoFolder)?;
    let mut writer = Writer {
        root,
        archive: ZipWriter::new(NamedTempFile::new_in(folder)?),
        done: 0,
        total: total_size(&placed)?,
        progress,
    };
    let operations = writer.add_files(&game, &about, &placed.files)?;
    if let Some(picture) = picture {
        let name = format!("media/icon.{}", picture.extension());
        writer.archive.start_file(name, options())?;
        writer.archive.write_all(&picture.bytes)?;
    }
    let manifest = toml::to_string(&Manifest {
        format_version: 1,
        id: about.id,
        name: about.name,
        version: about.version.to_string(),
        authors: [about.author],
        description: about.description,
        variants: [Variant {
            id: "files",
            games: [game.id],
            editions: [game.edition],
            operations,
        }],
    })?;
    writer.archive.start_file(MANIFEST_NAME, options())?;
    writer.archive.write_all(manifest.as_bytes())?;
    let temporary = writer.archive.finish()?;
    temporary.as_file().sync_all()?;
    // Nobody should receive a file that the application cannot open.
    ModPackage::open(temporary.path(), &PackageLimits::default())?;
    temporary
        .persist(output)
        .map_err(|error| Error::Io(error.error))?;
    Ok(describe(root, &game, &placed))
}

fn total_size(placed: &Placed) -> Result<u64> {
    let total = placed.files.iter().map(|file| file.size).sum();
    if total > MAX_TOTAL {
        return Err(Error::TooLarge);
    }
    Ok(total)
}

fn options() -> SimpleFileOptions {
    SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        .unix_permissions(0o644)
}

struct Writer<'a> {
    root: &'a Path,
    archive: ZipWriter<NamedTempFile>,
    done: u64,
    total: u64,
    progress: Progress<'a>,
}

impl Writer<'_> {
    fn add_files(
        &mut self,
        game: &Game,
        about: &About,
        files: &[ModFile],
    ) -> Result<Vec<Operation>> {
        let mut operations = Vec::with_capacity(files.len());
        let mut paks = BTreeSet::new();
        for file in files {
            let source = format!("content/{}", file.target);
            let (size, sha256) = self.add_file(file, &source, game.kind)?;
            let (kind, path) = match game.kind {
                Kind::Collection => ("replace", file.target.clone()),
                Kind::Port => {
                    let path = port_install_path(game.id, &about.name, &about.id, &file.target)?;
                    ("replace", path)
                }
                Kind::Unreal => ("add", format!("{TARGET_PREFIX}{sha256}.pak")),
            };
            if game.kind == Kind::Unreal && !paks.insert(sha256.clone()) {
                return Err(Error::SamePak(file.source.clone()));
            }
            operations.push(Operation {
                kind,
                target: Target { path },
                source,
                size,
                sha256,
            });
        }
        Ok(operations)
    }

    /// Returns the size and the digest of what was written.
    fn add_file(&mut self, file: &ModFile, name: &str, kind: Kind) -> Result<(u64, String)> {
        let unreadable = |error| Error::Unreadable(file.source.clone(), error);
        let options = match kind {
            // The PAK files are already compressed.
            Kind::Unreal => options()
                .compression_method(CompressionMethod::Stored)
                .large_file(true),
            Kind::Collection | Kind::Port => options(),
        };
        self.archive.start_file(name, options)?;
        let mut input = File::open(self.root.join(&file.source)).map_err(unreadable)?;
        let mut hasher = Sha256::new();
        let mut size = 0;
        let mut buffer = vec![0; 256 * 1024];
        loop {
            if !(self.progress)("packing", self.done, self.total) {
                return Err(Error::Cancelled);
            }
            let count = input.read(&mut buffer).map_err(unreadable)?;
            if count == 0 {
                return Ok((size, format!("{:x}", hasher.finalize())));
            }
            self.archive.write_all(&buffer[..count])?;
            hasher.update(&buffer[..count]);
            size += count as u64;
            self.done += count as u64;
        }
    }
}
