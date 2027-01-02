//! Downloads the files of a release. What is already in this computer is not downloaded again: the
//! part of another day, and the files of the installed version that did not change.

use moogle_source_download::{ReleaseError, ReleaseFile, Releases, RemoteFile, save_file};
use sha2::{Digest, Sha256};
use std::cell::Cell;
use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::{self, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;
use zip::ZipArchive;
use zip::result::ZipError;

use super::choose::ReleaseDownload;
use super::contents::place;
use super::fetched::{FOLDER, Fetched, FetchedFile, clear};
use super::remote_zip::{file_error, is_zip, open_zip, read_error};
use crate::archive::{Entry, checked_entries};
use crate::error::ImportError;
use crate::files::{rename, repository_path};
use crate::prepared::ImportProgress;

/// The first wait after losing the connection.
pub(crate) const PAUSE: Duration = Duration::from_secs(1);
/// Free space that must be left in the disk.
const SPACE_MARGIN: u64 = 64 * 1024 * 1024;

/// The disk is asked to write this much each time.
const BUFFER: usize = 256 * 1024;

const UNFINISHED: &str = "unfinished";

pub(crate) struct Fetcher<'a> {
    pub source: &'a dyn Releases,
    pub pause: Duration,
    /// Where the files stay until all of them are complete, so they can go on another day.
    pub downloads: &'a Path,
    /// The packages of the versions that the player has.
    pub installed: &'a [PathBuf],
    pub progress: ImportProgress<'a>,
}

/// One file of the release, or a ZIP.
struct Part<'a> {
    file: &'a ReleaseFile,
    /// It has the complete files in `files`, and the one that is being written.
    folder: PathBuf,
    archive: Option<ZipArchive<RemoteFile<'a>>>,
    missing: Vec<Entry>,
}

impl Fetcher<'_> {
    /// Leaves the files in the folder of the repository.
    pub fn fetch(&self, wanted: &ReleaseDownload, root: &Path) -> Result<(), ImportError> {
        let ready = Fetched::read(root)?;
        if ready.is_some_and(|ready| ready.mark == wanted.mark()) {
            return Ok(());
        }
        clear(root)?;
        (self.progress)("connecting", 0, None);
        let (done, total) = (Cell::new(0), Cell::new(None));
        let received = |bytes| {
            done.set(done.get() + bytes);
            if let Some(total) = total.get() {
                (self.progress)("downloading", done.get().min(total), Some(total));
            }
        };
        let mut parts = Vec::new();
        for chosen in &wanted.files {
            let mut part = self.look_into(&chosen.file, &received)?;
            if let Some(game) = &wanted.game {
                part.keep_used(game)?;
            }
            parts.push(part);
        }
        let package = parts.iter().map(Part::size).sum();
        self.keep_finished(&mut parts)?;
        // The files of the installed version are also copied, so it looks before.
        self.check_space(&parts, package)?;
        self.reuse_installed(&mut parts)?;
        done.set(0);
        total.set(Some(parts.iter().map(Part::left).sum()));
        for part in &mut parts {
            self.download(part, &received)?;
        }

        fs::create_dir_all(root.join(FOLDER))?;
        let mut files = Vec::new();
        for (number, (part, chosen)) in parts.iter().zip(&wanted.files).enumerate() {
            let folder = format!("{FOLDER}/{number}/");
            rename(&part.files(), &root.join(FOLDER).join(number.to_string()))?;
            // If it cannot be deleted now, it is deleted another day.
            let _ = fs::remove_dir_all(&part.folder);
            files.push(FetchedFile {
                name: part.file.name.clone(),
                folder,
                option: chosen.option.clone(),
            });
        }
        let mark = wanted.mark();
        Fetched { mark, files }.save(root)
    }

    fn look_into<'a>(
        &'a self,
        file: &'a ReleaseFile,
        received: &'a dyn Fn(u64),
    ) -> Result<Part<'a>, ImportError> {
        let digest = file.sha256.as_deref().unwrap_or_default();
        let key = format!("{}\n{}\n{digest}", file.url, file.size);
        let key = format!("{:x}", Sha256::digest(key));
        let folder = self.downloads.join(format!("download-{}", &key[..16]));
        fs::create_dir_all(folder.join("files"))?;
        // This also changes the date of the folder. The old ones are deleted.
        let _ = fs::remove_file(folder.join(UNFINISHED));
        File::create(folder.join(UNFINISHED))?;
        if !is_zip(file) {
            return Ok(Part {
                file,
                folder,
                archive: None,
                missing: vec![Entry::whole(file)],
            });
        }
        let remote = RemoteFile::new(self.source, file, self.pause, received);
        let (archive, missing) = open_zip(remote, file.size)?;
        Ok(Part {
            file,
            folder,
            archive: Some(archive),
            missing,
        })
    }

    /// Forgets the files of the ZIPs that were downloaded another day. The other ones are checked
    /// when they go on.
    fn keep_finished(&self, parts: &mut [Part<'_>]) -> Result<(), ImportError> {
        for part in parts.iter_mut().filter(|part| part.archive.is_some()) {
            let files = part.files();
            let mut missing = Vec::new();
            for entry in std::mem::take(&mut part.missing) {
                let path = repository_path(&files, &entry.name);
                if !is_complete(&path, &entry)? {
                    missing.push(entry);
                }
                (self.progress)("hashing", 0, None);
            }
            part.missing = missing;
        }
        Ok(())
    }

    /// Takes from the installed version the files that did not change.
    fn reuse_installed(&self, parts: &mut [Part<'_>]) -> Result<(), ImportError> {
        for package in self.installed {
            // If it cannot be read, everything is downloaded.
            let Ok(mut package) = File::open(package)
                .map_err(ZipError::Io)
                .and_then(ZipArchive::new)
            else {
                continue;
            };
            let Ok(entries) = checked_entries(&mut package) else {
                continue;
            };
            let total = parts.iter().map(|part| part.missing.len() as u64).sum();
            let mut done = 0;
            for part in parts.iter_mut() {
                let mut missing = Vec::new();
                for wanted in std::mem::take(&mut part.missing) {
                    (self.progress)("hashing", done, Some(total));
                    done += 1;
                    let same = entries.iter().filter(|entry| entry.is_like(&wanted));
                    let mut same = same.map(|entry| entry.index);
                    if !same.any(|index| part.copy(&mut package, index, &wanted).unwrap_or(false)) {
                        missing.push(wanted);
                    }
                }
                part.missing = missing;
            }
        }
        Ok(())
    }

    /// The package of the mod needs as much space as its files.
    fn check_space(&self, parts: &[Part<'_>], package: u64) -> Result<(), ImportError> {
        let missing: u64 = parts.iter().map(Part::space).sum();
        let required = missing + package + SPACE_MARGIN;
        if fs2::available_space(self.downloads)? < required {
            return Err(ImportError::NoSpace { required });
        }
        Ok(())
    }

    fn download(&self, part: &mut Part<'_>, received: &dyn Fn(u64)) -> Result<(), ImportError> {
        let files = part.files();
        let unfinished = part.unfinished();
        let missing = std::mem::take(&mut part.missing);
        let Some(archive) = part.archive.take() else {
            for entry in &missing {
                let output = repository_path(&files, &entry.name);
                save_file(self.source, part.file, &output, self.pause, received)?;
            }
            return Ok(());
        };
        std::thread::scope(|scope| {
            let mut remote = archive.into_inner();
            remote.download_ahead(scope, missing.iter().map(Entry::place));
            let mut archive = ZipArchive::new(remote).map_err(read_error)?;
            for entry in &missing {
                let contents = archive.by_index(entry.index).map_err(read_error)?;
                let mut file = BufWriter::with_capacity(BUFFER, File::create(&unfinished)?);
                let written = io::copy(&mut contents.take(entry.size + 1), &mut file);
                if written.map_err(file_error)? != entry.size {
                    return Err(ReleaseError::Damaged.into());
                }
                file.flush()?;
                drop(file);
                finish(&unfinished, &repository_path(&files, &entry.name))?;
            }
            Ok(())
        })
    }
}

impl Part<'_> {
    fn files(&self) -> PathBuf {
        self.folder.join("files")
    }

    fn unfinished(&self) -> PathBuf {
        self.folder.join(UNFINISHED)
    }

    /// Forgets what the game does not read, such as an installer.
    fn keep_used(&mut self, game: &str) -> Result<(), ImportError> {
        let names = self.missing.iter().map(|entry| entry.name.as_str());
        let used = place(game, &names.collect::<Vec<_>>())?;
        let used: BTreeSet<_> = used.into_iter().map(|(_, name)| name).collect();
        self.missing.retain(|entry| used.contains(&entry.name));
        if self.missing.is_empty() {
            let name = self.file.name.clone();
            return Err(ImportError::NothingForThisGame(name));
        }
        Ok(())
    }

    /// The size of the missing files once they are out of the ZIP.
    fn size(&self) -> u64 {
        self.missing.iter().map(|entry| entry.size).sum()
    }

    /// The space that they still need. A file without a ZIP can have its first part there.
    fn space(&self) -> u64 {
        let files = self.files();
        let there = self.missing.iter().filter(|_| self.archive.is_none());
        let there = there.filter_map(|entry| {
            let length = fs::metadata(repository_path(&files, &entry.name))
                .ok()?
                .len();
            (length <= entry.size).then_some(length)
        });
        self.size() - there.sum::<u64>()
    }

    /// The bytes that must be downloaded.
    fn left(&self) -> u64 {
        let missing = self.missing.iter();
        missing.map(|entry| entry.compressed_size).sum()
    }

    /// Copies a file of an installed package. Returns whether it is the right one.
    fn copy(
        &self,
        package: &mut ZipArchive<File>,
        index: usize,
        wanted: &Entry,
    ) -> Result<bool, ImportError> {
        let unfinished = self.unfinished();
        let mut digest = Digested {
            file: File::create(&unfinished)?,
            // The list of a ZIP already says enough of each file.
            digest: self.archive.is_none().then(Sha256::new),
        };
        io::copy(&mut package.by_index(index)?, &mut digest)?;
        if let Some(digest) = digest.digest {
            let digest = format!("{:x}", digest.finalize());
            if self.file.sha256.as_ref() != Some(&digest) {
                return Ok(false);
            }
        }
        drop(digest.file);
        finish(&unfinished, &repository_path(&self.files(), &wanted.name))?;
        Ok(true)
    }
}

struct Digested {
    file: File,
    digest: Option<Sha256>,
}

impl Write for Digested {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let count = self.file.write(bytes)?;
        if let Some(digest) = &mut self.digest {
            digest.update(&bytes[..count]);
        }
        Ok(count)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.file.flush()
    }
}

/// A file with its final name is always complete.
fn finish(unfinished: &Path, output: &Path) -> Result<(), ImportError> {
    if let Some(folder) = output.parent() {
        fs::create_dir_all(folder)?;
    }
    Ok(rename(unfinished, output)?)
}

/// The computer could have been turned off before the file was really in the disk.
fn is_complete(path: &Path, entry: &Entry) -> Result<bool, ImportError> {
    let Ok(mut file) = File::open(path) else {
        return Ok(false);
    };
    if file.metadata()?.len() != entry.size {
        return Ok(false);
    }
    let mut checksum = crc32fast::Hasher::new();
    let mut buffer = vec![0; BUFFER];
    loop {
        let count = file.read(&mut buffer)?;
        if count == 0 {
            return Ok(Some(checksum.finalize()) == entry.crc32);
        }
        checksum.update(&buffer[..count]);
    }
}
