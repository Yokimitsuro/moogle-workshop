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
pub(super) struct Wanted<'a> {
    /// Our mods, from the first one.
    pub(super) ours: &'a [&'a str],
    /// The mods of the player. The ones that are not in the list yet go in this order.
    pub(super) own: &'a [(String, bool)],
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

pub(super) fn line(name: &str, is_on: bool) -> String {
    format!("{name} = {}\n", if is_on { "on" } else { "off" })
}

/// Puts our mods first and forgets the ones that are not in the game.
pub(super) fn update(root: &Path, wanted: &Wanted<'_>) -> Result<()> {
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

fn merged(before: &[u8], wanted: &Wanted<'_>) -> Vec<u8> {
    let is_ours = |line: &&[u8]| entry(line).is_some_and(|(name, _)| is_days_mod_folder(&name));
    let lines = before.split_inclusive(|byte| *byte == b'\n');
    let mut others = lines.filter(|line| !is_ours(line)).peekable();
    let mut after = Vec::with_capacity(before.len());
    while let Some(comment) = others.next_if(|line| line.starts_with(b"#")) {
        after.extend_from_slice(comment);
    }
    for name in wanted.ours {
        end_line(&mut after);
        after.extend_from_slice(line(name, true).as_bytes());
    }
    let mut pending = wanted.own.iter().collect::<Vec<_>>();
    for old in others {
        let found = entry(old).and_then(|(name, is_on)| {
            let index = pending.iter().position(|(own, _)| *own == name)?;
            Some((pending.remove(index), is_on))
        });
        match found {
            Some(((name, is_on), was_on)) if *is_on != was_on => {
                after.extend_from_slice(line(name, *is_on).as_bytes());
            }
            _ => after.extend_from_slice(old),
        }
    }
    // The game turns on the mods that are not in its list, after the others. To turn one off
    // without changing the order, all of them have to be there.
    if pending.iter().any(|(_, is_on)| !is_on) {
        for (name, is_on) in pending {
            end_line(&mut after);
            after.extend_from_slice(line(name, *is_on).as_bytes());
        }
    }
    after
}

fn end_line(text: &mut Vec<u8>) {
    if !text.is_empty() && !text.ends_with(b"\n") {
        text.push(b'\n');
    }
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

    fn change(before: &str, ours: &[&str], own: &[(&str, bool)]) -> String {
        let own = own.iter().map(|(name, is_on)| ((*name).to_owned(), *is_on));
        let own = own.collect::<Vec<_>>();
        let after = merged(before.as_bytes(), &Wanted { ours, own: &own });
        assert_eq!(merged(&after, &Wanted { ours, own: &own }), after);
        String::from_utf8(after).unwrap()
    }

    #[test]
    fn our_mods_go_first_and_the_others_do_not_change() {
        let before = "# mine\nHD PACK = off\r\nOld (Moogle 0001) = on\n a=b = on\n";
        let after = change(before, &["Top (Moogle 00AA)", "Low (Moogle 00BB)"], &[]);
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
            change("# note", &["A (Moogle 0001)"], &[]),
            "# note\nA (Moogle 0001) = on\n"
        );
        assert_eq!(
            change("A = on", &[], &[("A", true), ("B", false)]),
            "A = on\nB = off\n"
        );
    }

    #[test]
    fn only_the_mods_that_change_are_written_again() {
        let before = "B = on\r\nA = off\nB = off\n# C = on\nD=on\n";
        assert_eq!(states(before.as_bytes()).len(), 3);
        assert_eq!(
            change(before, &[], &[("A", true), ("B", true), ("D", false)]),
            "B = on\r\nA = on\nB = off\n# C = on\nD = off\n"
        );
    }

    #[test]
    fn a_mod_that_the_game_has_not_listed_keeps_its_place() {
        let own = [("A", true), ("B", false), ("C", true)];
        assert_eq!(change("C = on\n", &[], &own), "C = on\nA = on\nB = off\n");
        assert_eq!(change("C = on\n", &[], &[("A", true)]), "C = on\n");
    }
}
