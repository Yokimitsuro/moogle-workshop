//! Where the files of some saves are: inside another file, or loose in a folder.

use std::fs::{self, File};
use std::io::Read as _;
use std::path::{Path, PathBuf};

use super::form::is_of_kh3;
use super::loose::{LARGEST_SAVE, Loose};
use super::{store, zipped};
use crate::archive::{Archive, NotRead};
use crate::error::{At as _, EditError, Result};
use crate::games::{bbs, melody};
use crate::kind::Kind;
use crate::lock::Accounts;

/// The largest memory card, with room to spare.
pub(super) const LARGEST_FILE: u64 = 160 * 1024 * 1024;
/// The one of a cartridge, when it only has what the game uses.
const SHORTEST_LIST: u64 = 0x8000;
/// Someone can choose the folder of everything by mistake.
const MOST_FILES: usize = 5_000;
const MOST_FOLDERS: usize = 3;

#[derive(Debug)]
pub(super) enum Source {
    Archive(PathBuf, Archive),
    Loose(Vec<Loose>),
}

impl Source {
    pub(super) fn open(path: &Path) -> Result<Self> {
        let accounts = Accounts::of(path);
        if let Some((zip, name)) = zipped::split(path) {
            return match Archive::read(zipped::read(zip, name)?, &accounts) {
                Ok(archive) => Ok(Self::Archive(path.to_owned(), archive)),
                Err(NotRead::Locked) => Err(EditError::OtherAccount),
                Err(NotRead::Other(_)) => Err(EditError::NoSaves(path.to_owned())),
            };
        }
        if zipped::is_zip(path) {
            let files = zipped::small(path)?.into_iter();
            let files =
                files.map(|(name, data)| Loose::new(&path.join(&name), name, data, &accounts));
            return Ok(Self::Loose(files.filter(Loose::can_be_in_zip).collect()));
        }
        let info = fs::metadata(path).at(path)?;
        if info.is_dir() {
            let mut files = Vec::new();
            let names = store::names(path);
            walk(path, "", MOST_FOLDERS, &mut |file, name, length| {
                let is_too_large = length > LARGEST_SAVE && !is_of_kh3(&file, length);
                if is_too_large || name.ends_with(melody::COPY) {
                    return Ok(());
                }
                if files.len() == MOST_FILES {
                    return Err(EditError::NoSaves(path.to_owned()));
                }
                let name = names.get(&name).cloned().unwrap_or(name);
                files.push(Loose::read(&file, name, &accounts)?);
                Ok(())
            })?;
            return Ok(Self::Loose(files));
        }
        if info.len() > LARGEST_FILE {
            return Err(EditError::NoSaves(path.to_owned()));
        }
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let name = name.into_owned();
        if is_of_kh3(path, info.len()) {
            return Ok(Self::Loose(vec![Loose::read(path, name, &accounts)?]));
        }
        Ok(match Archive::read(fs::read(path).at(path)?, &accounts) {
            Ok(archive) => Self::Archive(path.to_owned(), archive),
            Err(NotRead::Locked) => return Err(EditError::OtherAccount),
            Err(NotRead::Other(data)) => Self::Loose(vec![Loose::new(path, name, data, &accounts)]),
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

    /// Enough to know what it is, and what the list of saves shows.
    pub(super) fn start(&self, index: usize) -> Vec<u8> {
        match self {
            Self::Archive(_, archive) => archive.data(&archive.files[index]),
            Self::Loose(files) => files[index].start.clone(),
        }
    }

    pub(super) fn data(&self, index: usize) -> Result<Vec<u8>> {
        match self {
            Self::Archive(_, archive) => Ok(archive.data(&archive.files[index])),
            Self::Loose(files) => files[index].data(),
        }
    }

    pub(super) fn modified(&self, index: usize) -> Option<i64> {
        match self {
            Self::Archive(_, archive) => archive.files[index].modified,
            Self::Loose(files) => files[index].modified,
        }
    }

    /// Whether an account that is not in the folder could open something more.
    pub(super) fn is_closed(&self) -> bool {
        matches!(self, Self::Loose(files) if files.iter().any(Loose::is_closed))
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

    pub(super) fn start_of_names(&self) -> Option<&'static str> {
        match self {
            Self::Archive(_, archive) => archive.start_of_names(),
            Self::Loose(_) => None,
        }
    }

    /// Whether the file is the one of this game.
    pub(super) fn is_of(&self, kind: Kind) -> bool {
        match self {
            Self::Archive(_, archive) => archive.is_of(kind),
            Self::Loose(files) => kind == Kind::Kh3 && files.iter().any(Loose::is_large),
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

    /// The whole file, when its saves cannot go alone.
    pub(super) fn whole(&self) -> Option<&[u8]> {
        match self {
            Self::Archive(_, archive) => archive.whole(),
            Self::Loose(_) => None,
        }
    }

    /// The files of the disk that change, with what they have now.
    pub(super) fn finish(self) -> Result<Vec<(PathBuf, Vec<u8>)>> {
        Ok(match self {
            Self::Archive(path, archive) => vec![match zipped::split(&path) {
                Some((zip, name)) => {
                    let files = [(name.to_owned(), archive.finish()?)];
                    (zip.to_owned(), zipped::replace(zip, &files)?)
                }
                None => (path, archive.finish()?),
            }],
            Self::Loose(files) => {
                let files: Result<Vec<_>> = files.into_iter().map(Loose::finish).collect();
                zipped::together(files?.concat())?
            }
        })
    }
}

/// Other programs leave the ones from before next to the good one.
pub(super) fn is_old_copy(path: &Path) -> bool {
    path.extension().is_some_and(|end| end == "bak")
}

/// Birth by Sleep has a folder for each save on PlayStation 4, next to the files of the other games.
pub(super) fn is_alone(start: &[u8], length: u64) -> bool {
    length <= LARGEST_SAVE && start.starts_with(bbs::MARK)
}

/// The files of a folder that can have all the saves of a game, and the folders with the other saves
/// that go with them.
pub(super) fn lists(folder: &Path) -> Result<Vec<PathBuf>> {
    let mut found = Vec::new();
    let mut folders = Vec::new();
    let mut has_others = false;
    let mut count = 0;
    walk(folder, "", MOST_FOLDERS, &mut |path, _, length| {
        count += 1;
        if count > MOST_FILES || is_old_copy(&path) {
            return Ok(());
        }
        let parent = path.parent().map(Path::to_owned);
        if !folders.contains(&parent) && is_of_kh3(&path, length) {
            folders.push(parent);
            return Ok(());
        }
        let mut start = Vec::new();
        let read = File::open(&path).map(|file| file.take(4).read_to_end(&mut start));
        has_others |= read.is_ok() && is_alone(&start, length);
        let is_size = (SHORTEST_LIST..=LARGEST_FILE).contains(&length);
        // One that cannot be read is not the one of a save.
        let can_be = |file| Archive::can_be_list(file, length);
        if is_size && File::open(&path).and_then(can_be).unwrap_or_default() {
            found.push(path);
        }
        Ok(())
    })?;
    if has_others && !found.is_empty() {
        // It has the ones of KH III too.
        found.push(folder.to_owned());
    } else if !found.is_empty() {
        found.extend(folders.into_iter().flatten());
    }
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
