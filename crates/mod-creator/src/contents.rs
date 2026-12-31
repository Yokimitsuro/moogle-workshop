//! What goes into a new mod.

use moogle_formats_unreal_pak::{Error as PakError, PakWriter};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::fs::File;
use std::io::{self, Read, Write};
use std::path::Path;
use zip::CompressionMethod;
use zip::write::SimpleFileOptions;

use crate::Progress;
use crate::details::{About, ModDetails};
use crate::error::{Error, Result};
use crate::game::{self, Game, GameFiles, Kind};
use crate::icon::{self, Picture};
use crate::place::{ModFile, Placed, is_pak};
use crate::review::{FolderReview, Found, PlacedOption, describe, read};

const MAX_TOTAL: u64 = 16 * 1024 * 1024 * 1024;

/// The mod, already checked. Its files are still in the folder of the person.
pub(crate) struct Contents<'a> {
    root: &'a Path,
    installed: Option<&'a dyn GameFiles>,
    pub(crate) game: Game,
    pub(crate) about: About,
    pub(crate) picture: Option<Picture>,
    pub(crate) found: Found,
    size: u64,
}

impl<'a> Contents<'a> {
    pub(crate) fn read(
        root: &'a Path,
        game: &str,
        installed: Option<&'a dyn GameFiles>,
        details: &ModDetails,
        progress: Progress<'_>,
    ) -> Result<Self> {
        let game = game::find(game)?;
        let about = details.check(game.id)?;
        let picture = details.icon.as_deref().map(icon::read).transpose()?;
        let found = read(root, &game, installed, progress)?;
        if found.files().next().is_none() {
            return Err(Error::NoFiles);
        }
        let size = found.files().map(|file| file.size).sum();
        if size > MAX_TOTAL {
            return Err(Error::TooLarge);
        }
        Ok(Self {
            root,
            installed,
            game,
            about,
            picture,
            found,
            size,
        })
    }

    pub(crate) fn review(&self) -> FolderReview {
        describe(self.root, &self.game, &self.found)
    }

    /// The files that a part of the mod has inside. The loose ones of an Unreal game go together
    /// in a new PAK.
    pub(crate) fn files_of<'b>(&self, placed: &'b Placed) -> Vec<PackedFile<'b>> {
        let files = placed.files.iter();
        let is_loose = |file: &&ModFile| self.game.kind == Kind::Unreal && !is_pak(&file.target);
        let (loose, whole): (Vec<_>, Vec<_>) = files.partition(is_loose);
        let mut packed: Vec<_> = whole.into_iter().map(PackedFile::Whole).collect();
        if !loose.is_empty() {
            let name = format!("{}.pak", self.about.id);
            packed.push(PackedFile::NewPak(name, loose));
        }
        packed
    }

    /// Of the options with the same group, the player turns on only one.
    pub(crate) fn group_of(&self, option: &PlacedOption) -> Option<&str> {
        self.about.groups.get(&option.name).map(String::as_str)
    }

    /// How each file goes in a ZIP.
    pub(crate) fn zip_options(&self) -> SimpleFileOptions {
        let options = SimpleFileOptions::default().unix_permissions(0o644);
        match self.game.kind {
            // The PAK files are already compressed.
            Kind::Unreal => options
                .compression_method(CompressionMethod::Stored)
                .large_file(true),
            Kind::Collection | Kind::Port => {
                options.compression_method(CompressionMethod::Deflated)
            }
        }
    }

    pub(crate) fn copier<'b>(&'b self, progress: Progress<'b>) -> Copier<'b> {
        Copier {
            contents: self,
            paks: BTreeSet::new(),
            done: 0,
            progress,
        }
    }
}

/// A file inside the mod.
pub(crate) enum PackedFile<'a> {
    Whole(&'a ModFile),
    /// Its name, and the files of the game that go inside.
    NewPak(String, Vec<&'a ModFile>),
}

impl PackedFile<'_> {
    pub(crate) fn name(&self) -> &str {
        match self {
            Self::Whole(file) => &file.target,
            Self::NewPak(name, _) => name,
        }
    }

    pub(crate) fn size(&self) -> u64 {
        match self {
            Self::Whole(file) => file.size,
            Self::NewPak(_, files) => files.iter().map(|file| file.size).sum(),
        }
    }
}

/// Copies the files one by one, and tells how much is done.
pub(crate) struct Copier<'a> {
    contents: &'a Contents<'a>,
    paks: BTreeSet<String>,
    done: u64,
    progress: Progress<'a>,
}

impl Copier<'_> {
    /// Returns the size and the digest of what was written.
    pub(crate) fn copy(
        &mut self,
        file: &PackedFile<'_>,
        output: &mut dyn Write,
    ) -> Result<(u64, String)> {
        let mut output = Measured {
            output,
            size: 0,
            digest: Sha256::new(),
        };
        match file {
            PackedFile::Whole(file) if self.contents.game.is_melody() => {
                self.encode(file, &mut output)?;
            }
            PackedFile::Whole(file) => self.copy_whole(file, &mut output)?,
            PackedFile::NewPak(_, files) => self.make_pak(files, &mut output)?,
        }
        let sha256 = format!("{:x}", output.digest.finalize());
        // The game would load it only once.
        if self.contents.game.kind == Kind::Unreal && !self.paks.insert(sha256.clone()) {
            return Err(Error::SamePak(file.name().to_owned()));
        }
        Ok((output.size, sha256))
    }

    fn copy_whole(&mut self, file: &ModFile, output: &mut Measured<'_>) -> Result<()> {
        let unreadable = |error| Error::Unreadable(file.source.clone(), error);
        let mut input = self.open(file)?;
        let mut buffer = vec![0; 256 * 1024];
        loop {
            if !self.go_on(0) {
                return Err(Error::Cancelled);
            }
            let count = input.read(&mut buffer).map_err(unreadable)?;
            if count == 0 {
                return Ok(());
            }
            output.write_all(&buffer[..count])?;
            self.done += count as u64;
        }
    }

    fn encode(&mut self, file: &ModFile, output: &mut Measured<'_>) -> Result<()> {
        if !self.go_on(0) {
            return Err(Error::Cancelled);
        }
        let mut contents = Vec::new();
        self.open(file)?
            .read_to_end(&mut contents)
            .map_err(|error| Error::Unreadable(file.source.clone(), error))?;
        let game = self.contents.installed.ok_or(Error::NeedsGame)?;
        let contents = game.encode(&file.target, contents).map_err(Error::Game)?;
        output.write_all(&contents)?;
        self.done += file.size;
        Ok(())
    }

    fn make_pak(&mut self, files: &[&ModFile], output: &mut Measured<'_>) -> Result<()> {
        let mut pak = PakWriter::new(output);
        for file in files {
            let mut input = self.open(file)?;
            pak.add(&file.target, &mut input, &mut |bytes| self.go_on(bytes))
                .map_err(|error| match error {
                    PakError::Cancelled => Error::Cancelled,
                    PakError::Io(error) => Error::Unreadable(file.source.clone(), error),
                    error => Error::Pak(error),
                })?;
        }
        pak.finish().map_err(Error::Pak)?;
        Ok(())
    }

    fn open(&self, file: &ModFile) -> Result<File> {
        File::open(self.contents.root.join(&file.source))
            .map_err(|error| Error::Unreadable(file.source.clone(), error))
    }

    fn go_on(&mut self, bytes: u64) -> bool {
        self.done += bytes;
        (self.progress)("packing", self.done, self.contents.size)
    }
}

/// Knows what was written.
struct Measured<'a> {
    output: &'a mut dyn Write,
    size: u64,
    digest: Sha256,
}

impl Write for Measured<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.output.write_all(bytes)?;
        self.digest.update(bytes);
        self.size += bytes.len() as u64;
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.output.flush()
    }
}
