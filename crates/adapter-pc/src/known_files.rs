//! Says which files the game has, and which ones are still the same. It helps the people who
//! make mods.

use moogle_adapter_api::{GameNames, Observer};
use moogle_domain::InstallPath;
use moogle_formats_pc_package::path_hash;
use moogle_parallel::Stop;
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use crate::adapter::PcAdapter;
use crate::error::Result;
use crate::pair::{bundles_for_route, copy_decoded_route, route_decoded_size};
use crate::progress::check;
use crate::routes::{RouteTarget, split_remastered};
use crate::videos::video_path;

/// Where a file is: the package and its position there.
type Place = (usize, usize);

/// The packages are encrypted in blocks of this size.
const BLOCK: u64 = 16;

pub struct KnownFiles<'a> {
    adapter: &'a PcAdapter,
    /// A file can be in several packages.
    files: HashMap<[u8; 16], Vec<Place>>,
    /// The names of the HD parts of the files that were asked.
    parts: Mutex<HashMap<Place, Vec<String>>>,
}

impl PcAdapter {
    #[must_use]
    pub fn known_files(&self) -> KnownFiles<'_> {
        let mut files = HashMap::<_, Vec<_>>::new();
        for (package, pair) in self
            .pairs
            .iter()
            .enumerate()
            .filter(|(_, one)| one.implicit)
        {
            for (position, entry) in pair.index.entries().iter().enumerate() {
                files
                    .entry(entry.hash)
                    .or_default()
                    .push((package, position));
            }
        }
        KnownFiles {
            adapter: self,
            files,
            parts: Mutex::default(),
        }
    }
}

impl KnownFiles<'_> {
    /// The path with the capital letters that the game uses, or `None` when it does not have
    /// the file.
    #[must_use]
    pub fn find(&self, path: &str) -> Option<String> {
        if video_path(self.adapter.game, path).is_some() {
            return self.video(path).map(|(name, _)| name);
        }
        let Some((original, part)) = split_remastered(path) else {
            return self.original(path).map(|(name, _)| name);
        };
        let (original, places) = self.original(original)?;
        let part = places.iter().find_map(|place| self.part(*place, part))?;
        Some(format!("remastered/{original}/{part}"))
    }

    /// Whether each file has the same contents as the one of the game. The paths must be the ones
    /// that `find` returns.
    pub fn compare(
        &self,
        files: &[(&str, &Path)],
        observer: &mut Observer<'_>,
    ) -> Result<Vec<bool>> {
        let total = files.len() as u64;
        let mut progress = |done| check(observer, "comparing", done as u64, total).is_ok();
        let same = moogle_parallel::map(files, &mut progress, |(path, file), stop| -> Result<_> {
            Ok(self.is_same(path, file, stop).unwrap_or(false))
        })?;
        Ok(same)
    }

    /// The name and the file of a video, if `path` is one and the game has it.
    fn video(&self, path: &str) -> Option<(String, PathBuf)> {
        let root = &self.adapter.root;
        let video = video_path(self.adapter.game, path)?;
        let place = self.adapter.video_places(&video).ok()?.into_iter().next()?;
        let place = GameNames::new(root)
            .find(&InstallPath::new(place).ok()?)
            .ok()?;
        let file = root.join(place.as_path());
        let name = place.as_path().to_str()?.replace('\\', "/");
        let name = video_path(self.adapter.game, &name)?;
        file.is_file().then_some((name, file))
    }

    fn is_same(&self, path: &str, file: &Path, stop: &Stop) -> Result<bool> {
        if let Some((_, video)) = self.video(path) {
            let has_same_size = fs::metadata(&video)?.len() == fs::metadata(file)?.len();
            let hash = |file| crate::io::hash(file, &mut |_| !stop.requested());
            return Ok(has_same_size && hash(&video)? == hash(file)?);
        }
        let (original, target) = match split_remastered(path) {
            Some((original, part)) => (original, RouteTarget::Section(part.to_owned())),
            None => (path, RouteTarget::Base),
        };
        let Some(places) = self.files.get(&path_hash(original)) else {
            return Ok(false);
        };
        let (package, position) = places[0];
        let pair = &self.adapter.pairs[package];
        if self.is_empty((package, position)) {
            return Ok(true);
        }
        let bundle = bundles_for_route(&self.adapter.root, pair, position)?;
        let size = route_decoded_size(&bundle, &target)?;
        // Other programs also save the bytes that fill the last block.
        let with_padding = size.next_multiple_of(BLOCK);
        if ![size, with_padding].contains(&fs::metadata(file)?.len()) {
            return Ok(false);
        }
        let mut comparison = Comparison {
            file: BufReader::new(File::open(file)?),
            buffer: Vec::new(),
        };
        copy_decoded_route(
            &bundle,
            &target,
            &mut File::open(crate::io::file(&self.adapter.root, &pair.pkg)?)?,
            &mut comparison,
            "comparing",
            &mut |_| !stop.requested(),
        )?;
        Ok(true)
    }

    fn original(&self, path: &str) -> Option<(String, &[Place])> {
        spellings(path).into_iter().find_map(|name| {
            let places = self.files.get(&path_hash(&name))?;
            Some((name, places.as_slice()))
        })
    }

    /// The game has some files without contents, and does not use them. Other programs save there
    /// the bytes and the HD parts of the next file.
    fn is_empty(&self, (package, position): Place) -> bool {
        self.adapter.pairs[package].index.entries()[position].stored_size == 0
    }

    fn part(&self, place: Place, name: &str) -> Option<String> {
        if self.is_empty(place) {
            return Some(name.to_owned());
        }
        let mut parts = self.parts.lock().unwrap_or_else(PoisonError::into_inner);
        let names = parts.entry(place).or_insert_with(|| self.read_parts(place));
        let mut names = names.iter();
        names.find(|part| part.eq_ignore_ascii_case(name)).cloned()
    }

    fn read_parts(&self, (package, position): Place) -> Vec<String> {
        let pair = &self.adapter.pairs[package];
        bundles_for_route(&self.adapter.root, pair, position)
            .map(|bundle| bundle.sections.into_iter().map(|part| part.name).collect())
            .unwrap_or_default()
    }
}

/// The usual ways to write a name. The packages do not have the names, only a digest of each one,
/// so the capital letters matter.
fn spellings(path: &str) -> [String; 4] {
    let small = path.to_ascii_lowercase();
    let (folder, file) = small.rsplit_once('/').unwrap_or(("", &small));
    let slash = &small[folder.len()..small.len() - file.len()];
    let (name, end) = file.split_at(file.find('.').unwrap_or(file.len()));
    let big_name = format!("{folder}{slash}{}{end}", name.to_ascii_uppercase());
    [path.to_owned(), big_name, path.to_ascii_uppercase(), small]
}

/// Fails when what is written is not the same as the file.
struct Comparison {
    file: BufReader<File>,
    buffer: Vec<u8>,
}

impl Write for Comparison {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.buffer.resize(bytes.len(), 0);
        self.file.read_exact(&mut self.buffer)?;
        if self.buffer != bytes {
            return Err(io::Error::other("the file is different"));
        }
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
