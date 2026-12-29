//! The list of files of a Nintendo DS ROM.
//!
//! The header says where two tables are: one with the names, in folders, and one with the place
//! of each file.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::error::{Error, Result};

pub(crate) const HEADER: usize = 0x200;
const CODE: usize = 0x0c;
pub(crate) const CAPACITY: usize = 0x14;
const NAMES: usize = 0x40;
const PLACES: usize = 0x48;
pub(crate) const USED: usize = 0x80;
/// A game has at most this number of files and folders.
const MAX_FILES: usize = 0xf000;
const MAX_FOLDERS: usize = 0x1000;
const MAX_NAMES_SIZE: usize = 8 * 1024 * 1024;

/// Where a file is in the ROM.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Place {
    pub start: u32,
    pub end: u32,
}

impl Place {
    pub fn size(self) -> u32 {
        self.end - self.start
    }

    pub fn overlaps(self, other: Self) -> bool {
        self.start < other.end && other.start < self.end
    }
}

/// A ROM of the player. It is never changed.
#[derive(Debug)]
pub struct Rom {
    path: PathBuf,
    pub(crate) size: u64,
    pub(crate) modified: Option<SystemTime>,
    pub(crate) header: [u8; HEADER],
    pub(crate) places: Vec<Place>,
    /// Where the list of places is in the ROM.
    pub(crate) places_start: u32,
    /// The number of each file, by its path in lower case.
    names: BTreeMap<String, usize>,
}

impl Rom {
    pub fn open(path: &Path) -> Result<Self> {
        let mut file = File::open(path)?;
        let metadata = file.metadata()?;
        let size = metadata.len();
        let mut header = [0; HEADER];
        if size < HEADER as u64 {
            return Err(Error::Damaged("it is too small"));
        }
        file.read_exact(&mut header)?;
        let places_start = number(&header, PLACES)?;
        let places = read_part(&mut file, size, &header, PLACES, MAX_FILES * 8)?;
        let places = read_places(&places, size)?;
        let names = read_part(&mut file, size, &header, NAMES, MAX_NAMES_SIZE)?;
        let names = read_names(&names, places.len())?;
        Ok(Self {
            path: path.to_owned(),
            size,
            modified: metadata.modified().ok(),
            header,
            places,
            places_start,
            names,
        })
    }

    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// What identifies the game and its region. Some mods are only for one.
    #[must_use]
    pub fn fingerprint(&self) -> String {
        let code = &self.header[CODE..CODE + 4];
        format!("nds:{}", String::from_utf8_lossy(code))
    }

    /// The number of a file. Capital letters do not matter.
    pub(crate) fn find(&self, path: &str) -> Option<usize> {
        self.names.get(&path.to_ascii_lowercase()).copied()
    }

    /// The size that the header says that is in use.
    pub(crate) fn used(&self) -> Result<u32> {
        number(&self.header, USED)
    }
}

/// Reads the part of the ROM whose start and size are in the header.
fn read_part(
    file: &mut File,
    rom_size: u64,
    header: &[u8],
    field: usize,
    limit: usize,
) -> Result<Vec<u8>> {
    let start = u64::from(number(header, field)?);
    let size = number(header, field + 4)?;
    if size as usize > limit || start + u64::from(size) > rom_size {
        return Err(Error::Damaged("a table is out of place"));
    }
    let mut bytes = vec![0; size as usize];
    file.seek(SeekFrom::Start(start))?;
    file.read_exact(&mut bytes)?;
    Ok(bytes)
}

fn read_places(table: &[u8], rom_size: u64) -> Result<Vec<Place>> {
    let places = table.as_chunks::<8>().0.iter().map(|entry| {
        let place = Place {
            start: number(entry, 0)?,
            end: number(entry, 4)?,
        };
        if place.start > place.end || u64::from(place.end) > rom_size {
            return Err(Error::Damaged("a file is out of place"));
        }
        Ok(place)
    });
    places.collect()
}

/// The first part of the table has eight bytes for each folder: where its list of names is, and
/// the number of its first file.
fn read_names(table: &[u8], files: usize) -> Result<BTreeMap<String, usize>> {
    let folders = usize::from(short(table, 6)?);
    if folders == 0 || folders > MAX_FOLDERS {
        return Err(Error::Damaged("the number of folders is not possible"));
    }
    let mut names = BTreeMap::new();
    let mut seen = vec![false; folders];
    let mut pending = vec![(0, String::new())];
    while let Some((folder, parent)) = pending.pop() {
        // A folder inside itself would never end.
        let is_new = seen.get_mut(folder).filter(|seen| !**seen);
        *is_new.ok_or(Error::Damaged("the folders are mixed up"))? = true;
        let mut position = number(table, folder * 8)? as usize;
        let mut file = usize::from(short(table, folder * 8 + 4)?);
        loop {
            let kind = *part(table, position, 1)?.first().unwrap_or(&0);
            if kind == 0 {
                break;
            }
            let length = usize::from(kind & 0x7f);
            let name = part(table, position + 1, length)?;
            let name = String::from_utf8_lossy(name).to_ascii_lowercase();
            position += 1 + length;
            if kind & 0x80 != 0 {
                let child = usize::from(short(table, position)? & 0x0fff);
                position += 2;
                pending.push((child, format!("{parent}{name}/")));
            } else {
                if file >= files {
                    return Err(Error::Damaged("a file has no place"));
                }
                names.insert(format!("{parent}{name}"), file);
                file += 1;
            }
        }
    }
    Ok(names)
}

fn part(bytes: &[u8], start: usize, size: usize) -> Result<&[u8]> {
    let part = bytes.get(start..).and_then(|rest| rest.get(..size));
    part.ok_or(Error::Damaged("a table ends too soon"))
}

fn number(bytes: &[u8], position: usize) -> Result<u32> {
    let bytes = part(bytes, position, 4)?;
    Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

fn short(bytes: &[u8], position: usize) -> Result<u16> {
    let bytes = part(bytes, position, 2)?;
    Ok(u16::from_le_bytes([bytes[0], bytes[1]]))
}
