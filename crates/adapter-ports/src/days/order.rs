//! The list that says in which order the game loads its mods, and which ones are on. The first
//! one wins.
//!
//! The game writes it too, so the lines that do not have to change stay as they are.

use moogle_product_catalog::is_days_mod_folder;
use std::collections::BTreeMap;
use std::fs;
use std::io::{ErrorKind, Write as _};
use std::path::Path;

use crate::error::{Error, Result};

pub(crate) const ORDER: &str = "saves/mods/order.ini";
const MAX_BYTES: usize = 4 * 1024 * 1024;

/// The mods of a list, and whether they are on.
pub(super) type States = BTreeMap<String, bool>;

/// What the list must say.
#[derive(Default)]
pub(super) struct Wanted {
    /// From the first mod, and whether it is on.
    pub(super) mods: Vec<(String, bool)>,
    /// The mods of the player in the folder, in the order that the game reads them.
    pub(super) present: Vec<String>,
}

/// Reads a list. Without a file, it is empty.
pub(super) fn read(path: &Path) -> Result<Vec<u8>> {
    match fs::read(path) {
        Ok(text) if text.len() > MAX_BYTES => {
            Err(Error::Invalid("the mod order of the game is too large"))
        }
        Ok(text) => Ok(text),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(error.into()),
    }
}

/// The mods of the player in a list. When one is repeated, the game uses the first line.
pub(super) fn states(list: &[u8]) -> States {
    let mut states = States::new();
    for (name, is_on) in list.split(|byte| *byte == b'\n').filter_map(entry) {
        if !is_days_mod_folder(&name) {
            states.entry(name).or_insert(is_on);
        }
    }
    states
}

/// The mods of the player in a list, in its order.
pub(super) fn names(list: &[u8]) -> Vec<String> {
    let entries = list.split(|byte| *byte == b'\n').filter_map(entry);
    let mut names = Vec::new();
    for (name, _) in entries.filter(|(name, _)| !is_days_mod_folder(name)) {
        if !names.contains(&name) {
            names.push(name);
        }
    }
    names
}

pub(super) fn line(name: &str, is_on: bool) -> String {
    format!("{name} = {}\n", if is_on { "on" } else { "off" })
}

/// Writes the wanted order, and forgets our mods that are not in it.
pub(super) fn update(root: &Path, wanted: &Wanted) -> Result<()> {
    let path = root.join(ORDER);
    let before = read(&path)?;
    save(&path, &before, &merged(&before, wanted))
}

/// Writes a file at once, only if it is different.
pub(super) fn save(path: &Path, before: &[u8], after: &[u8]) -> Result<()> {
    if after == before {
        return Ok(());
    }
    let folder = path.parent().ok_or(Error::Invalid("no folder"))?;
    fs::create_dir_all(folder)?;
    let mut file = tempfile::NamedTempFile::new_in(folder)?;
    file.write_all(after)?;
    file.persist(path).map_err(|error| error.error)?;
    Ok(())
}

/// The line of a mod of the player, with the comments that it has before.
struct Block<'a> {
    name: String,
    is_on: bool,
    comments: Vec<&'a [u8]>,
    line: &'a [u8],
}

fn merged(before: &[u8], wanted: &Wanted) -> Vec<u8> {
    let mut lines = before.split_inclusive(|byte| *byte == b'\n').peekable();
    let mut after = Vec::with_capacity(before.len());
    while let Some(comment) = lines.next_if(|line| line.starts_with(b"#")) {
        after.extend_from_slice(comment);
    }
    let mut blocks = Vec::<Block<'_>>::new();
    let mut comments = Vec::new();
    for line in lines {
        match entry(line) {
            Some((name, _)) if is_days_mod_folder(&name) => {}
            Some((name, is_on)) if !blocks.iter().any(|block| block.name == name) => {
                blocks.push(Block {
                    name,
                    is_on,
                    comments: std::mem::take(&mut comments),
                    line,
                });
            }
            _ => comments.push(line),
        }
    }

    let is_new =
        |name: &String| !is_days_mod_folder(name) && !blocks.iter().any(|one| one.name == *name);
    let new = wanted.present.iter().filter(|name| is_new(name));
    let new = new.map(|name| (name.clone(), true)).collect::<Vec<_>>();
    // The game turns on the mods that are not in its list, after the others.
    let mods = wanted.mods.strip_suffix(&*new).unwrap_or(&wanted.mods);
    for (name, is_on) in mods {
        let found = blocks.iter().position(|block| block.name == *name);
        match found.map(|index| blocks.remove(index)) {
            Some(block) => write_block(&mut after, &block, *is_on),
            None => write_line(&mut after, line(name, *is_on).as_bytes()),
        }
    }
    for block in &blocks {
        write_block(&mut after, block, block.is_on);
    }
    for comment in comments {
        write_line(&mut after, comment);
    }
    after
}

fn write_block(text: &mut Vec<u8>, block: &Block<'_>, is_on: bool) {
    for comment in &block.comments {
        write_line(text, comment);
    }
    if is_on == block.is_on {
        write_line(text, block.line);
    } else {
        write_line(text, line(&block.name, is_on).as_bytes());
    }
}

fn write_line(text: &mut Vec<u8>, line: &[u8]) {
    if !text.is_empty() && !text.ends_with(b"\n") {
        text.push(b'\n');
    }
    text.extend_from_slice(line);
}

/// Reads a line. The name of a folder can also have `=`.
fn entry(line: &[u8]) -> Option<(String, bool)> {
    let line = String::from_utf8_lossy(line);
    let line = line.trim();
    if line.starts_with('#') {
        return None;
    }
    let (name, state) = line.rsplit_once('=')?;
    let name = name.trim_end();
    (!name.is_empty()).then(|| (name.to_owned(), state.trim_start() != "off"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `new` are the mods of the folder that the list does not have.
    fn change(before: &str, mods: &[(&str, bool)], new: &[&str]) -> String {
        let wanted = Wanted {
            mods: mods
                .iter()
                .map(|(name, is_on)| ((*name).to_owned(), *is_on))
                .collect(),
            present: new.iter().map(|name| (*name).to_owned()).collect(),
        };
        let after = merged(before.as_bytes(), &wanted);
        assert_eq!(merged(&after, &wanted), after);
        String::from_utf8(after).unwrap()
    }

    #[test]
    fn our_mods_come_and_go_without_changing_the_others() {
        let before = "# mine\nHD PACK = off\r\nOld (Moogle 0001) = on\n a=b = on\n";
        let ours = [("Top (Moogle 00AA)", true), ("Low (Moogle 00BB)", true)];
        let after = change(before, &ours, &[]);
        assert_eq!(
            after,
            "# mine\nTop (Moogle 00AA) = on\nLow (Moogle 00BB) = on\nHD PACK = off\r\n a=b = on\n"
        );
        assert_eq!(
            change(&after, &[], &[]),
            "# mine\nHD PACK = off\r\n a=b = on\n"
        );
        assert_eq!(change("", &[], &[]), "");
    }

    #[test]
    fn a_last_line_without_an_end_stays_whole() {
        assert_eq!(
            change("# note", &[("A (Moogle 0001)", true)], &[]),
            "# note\nA (Moogle 0001) = on\n"
        );
        assert_eq!(
            change("A = on", &[("A", true), ("B", false)], &["B"]),
            "A = on\nB = off\n"
        );
    }

    #[test]
    fn only_the_mods_that_change_are_written_again() {
        let before = "B = on\r\nA = off\nB = off\n# C = on\nD=on\n";
        assert_eq!(states(before.as_bytes()).len(), 3);
        assert_eq!(names(before.as_bytes()), ["B", "A", "D"]);
        assert_eq!(
            change(before, &[("B", true), ("A", true), ("D", false)], &[]),
            "B = on\r\nA = on\nB = off\n# C = on\nD = off\n"
        );
    }

    #[test]
    fn a_mod_moves_with_its_comments_and_can_come_back() {
        let before = "# head\nA = on\r\n# about B\n\nB = off\nC = on\n# end\n";
        let ours = ("Cloud (Moogle 00C1)", true);
        let moved = [("C", true), ours, ("B", false), ("A", true)];
        let after = change(before, &moved, &[]);
        assert_eq!(
            after,
            "# head\nC = on\nCloud (Moogle 00C1) = on\n# about B\n\nB = off\nA = on\r\n# end\n"
        );
        let back = [("A", true), ("B", false), ("C", true)];
        assert_eq!(change(&after, &back, &[]), before);
    }

    #[test]
    fn a_mod_that_the_game_has_not_listed_keeps_its_place() {
        let mods = [("C", true), ("A", true), ("B", false)];
        let list = "C = on\nA = on\nB = off\n";
        assert_eq!(change("C = on\n", &mods, &["A", "B"]), list);
        // The game would do the same without the line.
        assert_eq!(change("C = on\n", &mods[..2], &["A"]), "C = on\n");
        let first = [("A", true), ("C", true)];
        assert_eq!(change("C = on\n", &first, &["A"]), "A = on\nC = on\n");
    }
}
