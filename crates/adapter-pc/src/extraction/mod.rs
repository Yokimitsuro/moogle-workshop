//! Takes the files of the game out of its packages, so that people can edit them.
//!
//! The folder has the same shape as a mod: `obj/P_EX100.mdlx` for the original file and
//! `remastered/obj/P_EX100.mdlx/…` for its high-definition parts.

mod names;

use moogle_adapter_api::Observer;
use moogle_domain::VirtualPath;
use moogle_formats_pc_package::{Bundle, PackageError, path_hash};
use moogle_parallel::{Failure, Stop};
use std::collections::HashSet;
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime};
use tempfile::NamedTempFile;

use crate::adapter::PcAdapter;
use crate::error::{Error, Result};
use crate::games::{BBS_GAME, DDD_GAME, KH1_GAME, KH2_GAME, RECOM_GAME};
use crate::io;
use crate::pair::copy_decoded_route;
use crate::progress::check;
use crate::routes::RouteTarget;

/// What a game takes on the disk once it is extracted, more or less.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExtractionSize {
    pub original: u64,
    /// The high-definition pictures and sounds.
    pub remastered: u64,
}

/// Nothing for the games that cannot be extracted.
#[must_use]
pub fn extraction_size(game: &str) -> Option<ExtractionSize> {
    let (original, remastered) = match game {
        KH1_GAME => (4_000, 19_200),
        RECOM_GAME => (2_000, 12_300),
        KH2_GAME => (9_600, 35_800),
        BBS_GAME => (2_800, 16_600),
        DDD_GAME => (3_100, 49_100),
        _ => return None,
    };
    let megabytes = |size: u64| size * 1_000_000;
    Some(ExtractionSize {
        original: megabytes(original),
        remastered: megabytes(remastered),
    })
}

/// The date of an extracted file. Each name has its own one, so a file with another date was
/// edited, or it is a copy of another file.
#[must_use]
pub fn extraction_date(path: &str) -> SystemTime {
    /// 28 March 2002.
    const FIRST: u64 = 1_017_273_600;
    let digest = path_hash(&path.to_ascii_lowercase());
    let number = u32::from_le_bytes([digest[0], digest[1], digest[2], digest[3]]) % (1 << 26);
    // Some disks only keep even seconds.
    SystemTime::UNIX_EPOCH + Duration::from_secs(FIRST + u64::from(number) * 2)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Extracted {
    /// Files that are now in the folder.
    pub files: usize,
    /// Files of the game that could not be extracted, almost always because nobody knows
    /// their names.
    pub missing: usize,
}

/// A file of the game, with its high-definition parts.
struct Item {
    name: String,
    package: usize,
    position: usize,
    offset: u64,
    size: u64,
}

impl PcAdapter {
    /// Extracts the files that the folder does not have. The other ones are never changed,
    /// because the person can have edited them.
    pub fn extract(
        &self,
        folder: &Path,
        with_remastered: bool,
        observer: &mut Observer<'_>,
    ) -> Result<Extracted> {
        let (items, unnamed) = self.named_files();
        let packages = self
            .pairs
            .iter()
            .map(|pair| io::file(&self.root, &pair.pkg))
            .collect::<Result<Vec<_>>>()?;
        let total = items.iter().map(|item| item.size).sum();
        let done = AtomicU64::new(0);
        let mut progress = |_| {
            check(
                observer,
                "extracting-game",
                done.load(Ordering::Relaxed),
                total,
            )
            .is_ok()
        };
        let results = moogle_parallel::map(&items, &mut progress, |item, stop| {
            let output = Output { folder, stop };
            let result = self.extract_item(item, &packages[item.package], with_remastered, &output);
            done.fetch_add(item.size, Ordering::Relaxed);
            result
        })
        .map_err(|failure| match failure {
            Failure::Cancelled => Error::Cancelled,
            Failure::Task(error) => error,
        })?;
        let mut extracted = Extracted {
            files: 0,
            missing: unnamed,
        };
        for one in results {
            extracted.files += one.files;
            extracted.missing += one.missing;
        }
        Ok(extracted)
    }

    /// The files in the order of the disk, and how many have an unknown name.
    fn named_files(&self) -> (Vec<Item>, usize) {
        let mut names = names::names_of(self.game);
        let mut unnamed = 0;
        let mut seen = HashSet::new();
        let mut items = Vec::with_capacity(names.len());
        let pairs = self.pairs.iter().enumerate();
        for (package, pair) in pairs.filter(|(_, pair)| pair.implicit) {
            let start = items.len();
            for (position, entry) in pair.index.entries().iter().enumerate() {
                // Some files are in two packages, with the same contents. Others are empty.
                if entry.stored_size == 0 || !seen.insert(entry.hash) {
                    continue;
                }
                let Some(name) = names.remove(&entry.hash) else {
                    unnamed += 1;
                    continue;
                };
                items.push(Item {
                    name,
                    package,
                    position,
                    offset: entry.offset,
                    size: entry.stored_size.into(),
                });
            }
            items[start..].sort_by_key(|item| item.offset);
        }
        (items, unnamed)
    }

    fn extract_item(
        &self,
        item: &Item,
        package: &Path,
        with_remastered: bool,
        output: &Output<'_>,
    ) -> Result<Extracted> {
        let mut extracted = Extracted {
            files: 0,
            missing: 0,
        };
        let mut package = File::open(package)?;
        let entry = &self.pairs[item.package].index.entries()[item.position];
        let Some(bundle) = readable(Bundle::read(&mut package, entry).map_err(Into::into))? else {
            extracted.missing += 1;
            return Ok(extracted);
        };
        let parts = bundle
            .sections
            .iter()
            .filter(|_| with_remastered)
            .map(|part| {
                let path = format!("remastered/{}/{}", item.name, part.name);
                (path, RouteTarget::Section(part.name.clone()))
            });
        for (path, target) in std::iter::once((item.name.clone(), RouteTarget::Base)).chain(parts) {
            let saved = VirtualPath::new(&*path).is_ok()
                && readable(output.save(&path, &bundle, &target, &mut package))?.is_some();
            if saved {
                extracted.files += 1;
            } else {
                extracted.missing += 1;
            }
        }
        Ok(extracted)
    }
}

/// Where the files are written.
struct Output<'a> {
    folder: &'a Path,
    stop: &'a Stop,
}

impl Output<'_> {
    fn save(
        &self,
        path: &str,
        bundle: &Bundle,
        target: &RouteTarget,
        package: &mut File,
    ) -> Result<()> {
        let file = self.folder.join(path);
        if file.exists() {
            return Ok(());
        }
        let folder = file.parent().map_or_else(PathBuf::new, Path::to_owned);
        fs::create_dir_all(&folder)?;
        // The file appears only when it is complete.
        let mut temporary = NamedTempFile::new_in(&folder)?;
        let observer = &mut |_| !self.stop.requested();
        copy_decoded_route(
            bundle,
            target,
            package,
            temporary.as_file_mut(),
            "extracting-game",
            observer,
        )?;
        // Without its date, the file is compared with the game later.
        let _ = temporary.as_file().set_modified(extraction_date(path));
        match temporary.persist_noclobber(&file) {
            // Some disks cannot rename without replacing.
            Err(error) if !file.exists() => {
                error.file.persist(&file).map_err(|error| error.error)?;
                Ok(())
            }
            _ => Ok(()),
        }
    }
}

/// Nothing when the package has something that is not understood. The rest can be extracted.
fn readable<T>(result: Result<T>) -> Result<Option<T>> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(Error::Format(PackageError::Io(error))) => Err(error.into()),
        Err(Error::Format(PackageError::Cancelled)) => Err(Error::Cancelled),
        Err(Error::Format(_)) => Ok(None),
        Err(error) => Err(error),
    }
}
