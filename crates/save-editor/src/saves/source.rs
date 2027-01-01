//! Where the files of some saves are: inside another file, or loose in a folder.

use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use super::zipped;
use crate::archive::Archive;
use crate::error::{At as _, EditError, Result};
use crate::kind::Kind;

/// The largest memory card, with room to spare.
pub(super) const LARGEST_FILE: u64 = 160 * 1024 * 1024;
/// No save of these games is longer.
const LARGEST_SAVE: u64 = 0x20000;
/// Someone can choose the folder of everything by mistake.
const MOST_FILES: usize = 5_000;
const MOST_FOLDERS: usize = 3;

#[derive(Debug)]
pub(super) enum Source {
    Archive(PathBuf, Archive),
    Loose(Vec<Loose>),
}

#[derive(Debug)]
pub(super) struct Loose {
    path: PathBuf,
    /// From the folder that the player chose.
    name: String,
    data: Vec<u8>,
    modified: Option<i64>,
    is_changed: bool,
}

impl Source {
    pub(super) fn open(path: &Path) -> Result<Self> {
        if let Some((zip, name)) = zipped::split(path) {
            let archive = Archive::read(zipped::read(zip, name)?);
            let archive = archive.map_err(|_| EditError::NoSaves(path.to_owned()))?;
            return Ok(Self::Archive(path.to_owned(), archive));
        }
        let info = fs::metadata(path).at(path)?;
        if info.is_dir() {
            let mut files = Vec::new();
            walk(path, "", MOST_FOLDERS, &mut |file, name, length| {
                if length > LARGEST_SAVE {
                    return Ok(());
                }
                if files.len() == MOST_FILES {
                    return Err(EditError::NoSaves(path.to_owned()));
                }
                let data = fs::read(&file).at(&file)?;
                files.push(Loose::new(&file, name, data));
                Ok(())
            })?;
            return Ok(Self::Loose(files));
        }
        if info.len() > LARGEST_FILE {
            return Err(EditError::NoSaves(path.to_owned()));
        }
        Ok(match Archive::read(fs::read(path).at(path)?) {
            Ok(archive) => Self::Archive(path.to_owned(), archive),
            Err(data) => {
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                Self::Loose(vec![Loose::new(path, name.into_owned(), data)])
            }
        })
    }

    pub(super) fn len(&self) -> usize {
        match self {
            Self::Archive(_, archive) => archive.files.len(),
            Self::Loose(files) => files.len(),
        }
    }

    pub(super) fn name(&self, index: usize) -> &str {
        match self {
            Self::Archive(_, archive) => &archive.files[index].name,
            Self::Loose(files) => &files[index].name,
        }
    }

    pub(super) fn data(&self, index: usize) -> Vec<u8> {
        match self {
            Self::Archive(_, archive) => archive.data(&archive.files[index]),
            Self::Loose(files) => files[index].data.clone(),
        }
    }

    pub(super) fn modified(&self, index: usize) -> Option<i64> {
        match self {
            Self::Archive(_, archive) => archive.files[index].modified,
            Self::Loose(files) => files[index].modified,
        }
    }

    pub(super) fn is_read_only(&self) -> bool {
        matches!(self, Self::Archive(_, archive) if archive.is_read_only())
    }

    /// Only the files of a computer and of PlayStation 4 can have new slots.
    pub(super) fn names_of_slots(&self) -> Option<Vec<&str>> {
        match self {
            Self::Archive(_, archive) if archive.has_slots() => {
                let files = archive.files.iter();
                Some(files.map(|file| file.name.as_str()).collect())
            }
            _ => None,
        }
    }

    /// Whether the file is the one of this game.
    pub(super) fn is_of(&self, kind: Kind) -> bool {
        match self {
            Self::Archive(_, archive) => archive.room() == Some(kind.room()),
            Self::Loose(_) => false,
        }
    }

    pub(super) fn replace(&mut self, index: usize, data: &[u8], now: i64) -> Result<()> {
        if self.is_read_only() {
            return Err(EditError::ReadOnly);
        }
        match self {
            Self::Archive(_, archive) => archive.replace(index, data, now),
            Self::Loose(files) => files[index].replace(data),
        }
    }

    pub(super) fn add(&mut self, files: &[(String, Vec<u8>)], now: i64) -> Result<()> {
        match self {
            Self::Archive(_, archive) => archive.add(files, now),
            Self::Loose(_) => Err(EditError::ReadOnly),
        }
    }

    /// The files of the disk that change, with what they have now.
    pub(super) fn finish(self) -> Result<Vec<(PathBuf, Vec<u8>)>> {
        Ok(match self {
            Self::Archive(path, archive) => vec![match zipped::split(&path) {
                Some((zip, name)) => {
                    let data = zipped::replace(zip, name, &archive.finish())?;
                    (zip.to_owned(), data)
                }
                None => (path, archive.finish()),
            }],
            Self::Loose(files) => {
                let files = files.into_iter().filter(|file| file.is_changed);
                files.map(|file| (file.path, file.data)).collect()
            }
        })
    }
}

impl Loose {
    fn new(path: &Path, name: String, data: Vec<u8>) -> Self {
        let date = fs::metadata(path).and_then(|file| file.modified()).ok();
        let date = date.and_then(|date| date.duration_since(UNIX_EPOCH).ok());
        Self {
            path: path.to_owned(),
            name,
            data,
            modified: date.and_then(|date| i64::try_from(date.as_secs()).ok()),
            is_changed: false,
        }
    }

    /// A console expects the same length as before.
    fn replace(&mut self, data: &[u8]) -> Result<()> {
        if data.len() > self.data.len() {
            return Err(EditError::TooLarge);
        }
        self.data.fill(0);
        self.data[..data.len()].copy_from_slice(data);
        self.is_changed = true;
        Ok(())
    }
}

/// The files of a folder that can have all the saves of a game.
pub(super) fn lists(folder: &Path) -> Result<Vec<PathBuf>> {
    let mut found = Vec::new();
    let mut count = 0;
    walk(folder, "", MOST_FOLDERS, &mut |path, _, length| {
        count += 1;
        let is_size = (LARGEST_SAVE..=LARGEST_FILE).contains(&length) && count <= MOST_FILES;
        // One that cannot be read is not the one of a save.
        let can_be = |file| Archive::can_be_list(file, length);
        if is_size && File::open(&path).and_then(can_be).unwrap_or_default() {
            found.push(path);
        }
        Ok(())
    })?;
    Ok(found)
}

/// Goes through the files of a folder, and of the folders that it has. Links are left out, because
/// they can go anywhere.
fn walk(
    folder: &Path,
    start: &str,
    folders: usize,
    visit: &mut dyn FnMut(PathBuf, String, u64) -> Result<()>,
) -> Result<()> {
    for entry in fs::read_dir(folder).at(folder)? {
        let entry = entry.at(folder)?;
        let path = entry.path();
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        let info = entry.metadata().at(&path)?;
        if info.is_dir() && folders > 0 {
            walk(&path, &format!("{start}{name}/"), folders - 1, visit)?;
        } else if info.is_file() {
            visit(path, format!("{start}{name}"), info.len())?;
        }
    }
    Ok(())
}
