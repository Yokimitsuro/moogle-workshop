//! A whole memory card of PlayStation 2, such as the ones of PCSX2. It is a small disk: a table
//! says which piece comes after each one.

use std::collections::BTreeSet;
use std::ops::Range;

use super::Inner;
use crate::bytes::{name, numbers, part, size_at, u16_at};

const START: &[u8] = b"Sony PS2 Memory Card Format ";
const PAGE: usize = 512;
/// A piece of the disk is two pages.
const PAGES: usize = 2;
const PIECE: usize = PAGE * PAGES;
/// Some files also have the check of each page.
const CHECK: usize = 16;
/// What one check covers.
const CHECKED: usize = 128;

const ENTRY: usize = 512;
const IS_THERE: u16 = 0x8000;
const FILE: u16 = 0x10;
const FOLDER: u16 = 0x20;

const USED: u32 = 0x8000_0000;
const LAST: u32 = 0x7FFF_FFFF;

/// How its pages are in the file.
#[derive(Debug)]
pub(super) struct Card {
    /// The room of a page, with its check if it has one.
    page: usize,
}

struct Disk<'a> {
    bytes: &'a [u8],
    card: Card,
    /// The first piece that files can use.
    first: usize,
    /// How many of them there are.
    count: usize,
    /// The next piece of each one.
    next: Vec<u32>,
}

pub(super) fn read(bytes: &[u8]) -> Option<(Card, Vec<Inner>)> {
    let disk = Disk::open(bytes)?;
    let root = size_at(bytes, 60)?;
    let mut files = Vec::new();
    // The first entry of a folder is the folder itself, and has how many there are.
    let count = size_at(&disk.join(&disk.piece(root)?), 4)?;
    for (folder_name, folder) in disk.entries(root, count, FOLDER)? {
        let Some(inside) = disk.entries(size_at(&folder, 16)?, size_at(&folder, 4)?, FILE) else {
            continue;
        };
        for (name, entry) in inside {
            let length = size_at(&entry, 4)?;
            // An empty file has no pieces.
            if let Some(parts) = disk.chain(size_at(&entry, 16)?, length) {
                files.push(Inner {
                    name: format!("{folder_name}/{name}"),
                    modified: None,
                    parts,
                });
            }
        }
    }
    Some((disk.card, files))
}

impl<'a> Disk<'a> {
    fn open(bytes: &'a [u8]) -> Option<Self> {
        bytes.starts_with(START).then_some(())?;
        let is_usual = u16_at(bytes, 40)? == 512 && u16_at(bytes, 42)? == 2;
        let pieces = size_at(bytes, 48).filter(|count| is_usual && *count > 0)?;
        let page = bytes.len() / (pieces * PAGES);
        ([PAGE, PAGE + CHECK].contains(&page) && bytes.len() == page * pieces * PAGES)
            .then_some(())?;
        let count = size_at(bytes, 56).filter(|count| *count <= pieces)?;
        let mut disk = Self {
            bytes,
            card: Card { page },
            first: 0,
            count: pieces,
            next: Vec::new(),
        };
        // The table is in pieces too, and the first page says where their lists are.
        let in_piece = PIECE / 4;
        let tables = count.div_ceil(in_piece);
        let mut next = Vec::new();
        let read = |piece: u32| Some(disk.join(&disk.piece(usize::try_from(piece).ok()?)?));
        for list in numbers(part(bytes, 80, 32 * 4)?).take(tables.div_ceil(in_piece)) {
            let list = read(list)?;
            for table in numbers(&list).take(tables - next.len() / in_piece) {
                next.extend(numbers(&read(table)?));
            }
        }
        disk.first = size_at(bytes, 52)?;
        disk.count = count;
        disk.next = next;
        Some(disk)
    }

    fn piece(&self, index: usize) -> Option<Vec<Range<usize>>> {
        let page = (index < self.count).then_some((self.first + index) * PAGES)?;
        let pages = (page..page + PAGES).map(|page| {
            let start = page * self.card.page;
            part(self.bytes, start, self.card.page)?;
            Some(start..start + PAGE)
        });
        pages.collect()
    }

    fn join(&self, parts: &[Range<usize>]) -> Vec<u8> {
        let parts = parts.iter().map(|part| &self.bytes[part.clone()]);
        parts.flatten().copied().collect()
    }

    /// The parts of a file. None when the table is wrong, so nothing is written in another file.
    fn chain(&self, first: usize, length: usize) -> Option<Vec<Range<usize>>> {
        let mut parts = Vec::new();
        let mut seen = BTreeSet::new();
        let (mut index, mut rest) = (first, length);
        while rest > 0 {
            seen.insert(index).then_some(())?;
            for page in self.piece(index)? {
                let used = rest.min(PAGE);
                if used > 0 {
                    parts.push(page.start..page.start + used);
                }
                rest -= used;
            }
            let next = self.next.get(index).filter(|next| **next & USED > 0)?;
            let next = next & LAST;
            if rest > 0 {
                index = usize::try_from(next).ok()?;
            } else {
                (next == LAST).then_some(())?;
            }
        }
        Some(parts)
    }

    /// The names of this kind that a folder has, with everything that it says about them.
    fn entries(&self, first: usize, count: usize, kind: u16) -> Option<Vec<(String, Vec<u8>)>> {
        let folder = self.join(&self.chain(first, count.checked_mul(ENTRY)?)?);
        let (entries, _) = folder.as_chunks::<ENTRY>();
        let entries = entries.iter().filter_map(|entry| {
            let mode = u16_at(entry, 0)?;
            let name = name(&entry[0x40..0x60])?;
            let is_right = mode & IS_THERE > 0 && mode & kind > 0 && !name.starts_with('.');
            is_right.then(|| (name.to_owned(), entry.to_vec()))
        });
        Some(entries.collect())
    }
}

impl Card {
    /// Writes the check of the pages that the files use.
    pub(super) fn finish(&self, bytes: &mut [u8], files: &[Inner]) {
        if self.page == PAGE {
            return;
        }
        for part in files.iter().flat_map(|file| &file.parts) {
            let start = part.start;
            for index in 0..PAGE / CHECKED {
                let from = start + index * CHECKED;
                let check = check(&bytes[from..from + CHECKED]);
                let to = start + PAGE + index * check.len();
                bytes[to..to + check.len()].copy_from_slice(&check);
            }
        }
    }
}

/// Finds and repairs one wrong bit of 128 bytes: a parity of the columns, and the lines that have
/// an odd number of bits, from the front and from the back.
fn check(bytes: &[u8]) -> [u8; 3] {
    const COLUMNS: [u8; 7] = [0x55, 0x33, 0x0F, 0x00, 0xAA, 0xCC, 0xF0];
    let is_odd = |byte: u8| u8::from(byte.count_ones() % 2 == 1);
    let mut check = [0x77, 0x7F, 0x7F];
    for (line, byte) in (0..).zip(bytes) {
        for (bit, column) in COLUMNS.iter().enumerate() {
            check[0] ^= is_odd(byte & column) << bit;
        }
        if is_odd(*byte) == 1 {
            check[1] ^= 0x7F ^ line;
            check[2] ^= line;
        }
    }
    check
}
