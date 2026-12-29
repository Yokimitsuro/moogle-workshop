//! The list that says in which order the game loads its mods. The first one wins.
//!
//! The game writes it too, so the lines of the other mods stay as they are.

use moogle_product_catalog::is_days_mod_folder;
use std::io::{ErrorKind, Write as _};
use std::path::Path;

use crate::error::{Error, Result};

const FOLDER: &str = "saves/mods";
const FILE: &str = "order.ini";
const MAX_BYTES: usize = 4 * 1024 * 1024;

/// Puts our mods first, in this order, and forgets the ones that are not in the game.
pub(super) fn update(root: &Path, ours: &[&str]) -> Result<()> {
    let folder = root.join(FOLDER);
    let path = folder.join(FILE);
    let before = match std::fs::read(&path) {
        Ok(text) if text.len() > MAX_BYTES => {
            return Err(Error::Invalid("the mod order of the game is too large"));
        }
        Ok(text) => text,
        Err(error) if error.kind() == ErrorKind::NotFound => Vec::new(),
        Err(error) => return Err(error.into()),
    };
    let after = merged(&before, ours);
    if after == before {
        return Ok(());
    }
    std::fs::create_dir_all(&folder)?;
    let mut file = tempfile::NamedTempFile::new_in(&folder)?;
    file.write_all(&after)?;
    file.persist(&path).map_err(|error| error.error)?;
    Ok(())
}

fn merged(before: &[u8], ours: &[&str]) -> Vec<u8> {
    let lines = before.split_inclusive(|byte| *byte == b'\n');
    let mut others = lines.filter(|line| !is_ours(line)).peekable();
    let mut after = Vec::with_capacity(before.len());
    while let Some(comment) = others.next_if(|line| line.starts_with(b"#")) {
        after.extend_from_slice(comment);
    }
    if !after.is_empty() && !after.ends_with(b"\n") && !ours.is_empty() {
        after.push(b'\n');
    }
    for name in ours {
        after.extend_from_slice(format!("{name} = on\n").as_bytes());
    }
    for line in others {
        after.extend_from_slice(line);
    }
    after
}

/// The name of a folder can also have `=`.
fn is_ours(line: &[u8]) -> bool {
    let line = String::from_utf8_lossy(line);
    line.rsplit_once('=')
        .is_some_and(|(name, _)| is_days_mod_folder(name.trim()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn our_mods_go_first_and_the_others_do_not_change() {
        let before = b"# mine\nHD PACK = off\r\nOld (Moogle 0001) = on\n a=b = on\n";
        let after = merged(before, &["Top (Moogle 00AA)", "Low (Moogle 00BB)"]);
        assert_eq!(
            String::from_utf8(after.clone()).unwrap(),
            "# mine\nTop (Moogle 00AA) = on\nLow (Moogle 00BB) = on\nHD PACK = off\r\n a=b = on\n"
        );
        assert_eq!(
            merged(&after, &["Top (Moogle 00AA)", "Low (Moogle 00BB)"]),
            after
        );
        assert_eq!(merged(&after, &[]), b"# mine\nHD PACK = off\r\n a=b = on\n");
        assert_eq!(merged(b"", &[]), b"");
    }

    #[test]
    fn a_last_line_without_an_end_stays_whole() {
        assert_eq!(
            merged(b"# note", &["A (Moogle 0001)"]),
            b"# note\nA (Moogle 0001) = on\n"
        );
    }
}
