//! Windows gives a name without sense to each file of a game of the Microsoft Store, and keeps the
//! name that the game gave it in another file of the folder.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use crate::bytes::part;

/// How this file starts. Its end is a number, that is higher after each change.
const NAMES: &str = "container.";
const FIRST: usize = 8;
/// The name, the code that it has in the cloud, and the one of here.
const NAME: usize = 128;
const CODE: usize = 16;
const LENGTH: usize = NAME + CODE * 2;

/// The name of each file, by the one that it has in the folder.
pub(super) fn names(folder: &Path) -> BTreeMap<String, String> {
    let files = fs::read_dir(folder).into_iter().flatten().flatten();
    let last = files.filter_map(|file| {
        let name = file.file_name().into_string().ok()?;
        Some((name.strip_prefix(NAMES)?.parse::<u32>().ok()?, file.path()))
    });
    let list = last.max().and_then(|(_, path)| fs::read(path).ok());
    list.as_deref().map(read).unwrap_or_default()
}

fn read(list: &[u8]) -> BTreeMap<String, String> {
    let files = list.get(FIRST..).unwrap_or_default();
    let files = files.as_chunks::<LENGTH>().0.iter();
    let files = files.filter_map(|file| {
        let letters = file[..NAME].as_chunks::<2>().0.iter();
        let letters = letters.map(|letter| u16::from_le_bytes(*letter));
        let letters: Vec<_> = letters.take_while(|letter| *letter != 0).collect();
        let name = String::from_utf16(&letters).ok()?;
        Some((code(part(file, NAME + CODE, CODE)?), name))
    });
    files.collect()
}

/// The first three parts of a code have their bytes the other way round.
fn code(bytes: &[u8]) -> String {
    const ORDER: [usize; CODE] = [3, 2, 1, 0, 5, 4, 7, 6, 8, 9, 10, 11, 12, 13, 14, 15];
    let bytes = ORDER.iter().filter_map(|at| bytes.get(*at));
    bytes.map(|byte| format!("{byte:02X}")).collect()
}
