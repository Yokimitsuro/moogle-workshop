//! How the disk keeps a save of this game: made small, and locked with the account of the player.
//! A save that comes from a console can be without some of it.

use flate2::Compression;
use flate2::read::{DeflateDecoder, DeflateEncoder};
use md5::{Digest as _, Md5};
use moogle_formats_mom_bundle::{Password, encrypt, open};
use sha2::{Digest as _, Sha256};
use std::ffi::OsString;
use std::fs;
use std::io::Read as _;
use std::path::{Path, PathBuf};

use super::table::{with_table, without_table};
use crate::lock::Accounts;

/// Many times what a complete save has.
const LARGEST: u64 = 64 * 1024 * 1024;
const LENGTH: usize = 4;
/// The second copy of a save, that the game has next to it. It uses it when the first one is
/// damaged.
pub(crate) const COPY: &str = ".mrr";
const CHECK: &str = ".sum";

#[derive(Debug, Clone)]
pub(crate) struct Cover {
    /// It says first how long it is.
    has_length: bool,
    password: Option<Password>,
    is_small: bool,
}

/// The one that the game makes for an account.
fn password(account: &str) -> Password {
    let text = Sha256::digest(format!("aee4b778{account}753e7237"));
    Password::exact(&format!("{text:x}"))
}

fn without_length(bytes: &[u8]) -> Option<&[u8]> {
    let (length, inside) = bytes.split_first_chunk::<LENGTH>()?;
    let length = usize::try_from(u32::from_le_bytes(*length)).ok()?;
    (length == inside.len()).then_some(inside)
}

/// Whether it looks like one that needs an account.
pub(crate) fn is_locked(bytes: &[u8]) -> bool {
    let inside = without_length(bytes);
    inside.is_some_and(|inside| inside.len() > 32 && inside.len().is_multiple_of(16))
}

/// The save, and whether it was made small.
fn grown(bytes: &[u8]) -> Option<(Vec<u8>, bool)> {
    if let Some(save) = with_table(bytes) {
        return Some((save, false));
    }
    let mut save = Vec::new();
    let mut decoder = DeflateDecoder::new(bytes).take(LARGEST);
    decoder.read_to_end(&mut save).ok()?;
    Some((with_table(&save)?, true))
}

impl Cover {
    /// The save with its table, and what it had around. `None` when it is not one of this game, or
    /// is of another account.
    pub(crate) fn open(bytes: &[u8], accounts: &Accounts) -> Option<(Vec<u8>, Self)> {
        let inside = without_length(bytes);
        let (has_length, inside) = (inside.is_some(), inside.unwrap_or(bytes));
        let with = |password| {
            move |(save, is_small)| {
                let cover = Self {
                    has_length,
                    password,
                    is_small,
                };
                (save, cover)
            }
        };
        if let Some(save) = grown(inside) {
            return Some(with(None)(save));
        }
        // Trying the accounts is slow.
        let is_locked = is_locked(bytes);
        accounts.names().filter(|_| is_locked).find_map(|account| {
            let password = password(account);
            let save = grown(&open(inside.to_vec(), &password)?)?;
            Some(with(Some(password))(save))
        })
    }

    /// The same save for the disk.
    fn close(&self, data: &[u8]) -> Option<Vec<u8>> {
        let mut save = without_table(data)?;
        if self.is_small {
            let mut small = Vec::new();
            let mut encoder = DeflateEncoder::new(&save[..], Compression::best());
            encoder.read_to_end(&mut small).ok()?;
            save = small;
        }
        if let Some(password) = &self.password {
            save = encrypt(save, password);
        }
        if self.has_length {
            let length = u32::try_from(save.len()).ok()?;
            save.splice(..0, length.to_le_bytes());
        }
        Some(save)
    }

    /// The save, its second copy and the checks of both, but only the ones that were already there.
    pub(crate) fn files(&self, path: &Path, data: &[u8]) -> Option<Vec<(PathBuf, Vec<u8>)>> {
        let save = self.close(data)?;
        let inside = without_length(&save).filter(|_| self.has_length);
        let check = Md5::digest(inside.unwrap_or(&save)).to_vec();
        let copy = with_end(path, COPY);
        let others = [
            (with_end(path, CHECK), &check),
            (with_end(&copy, CHECK), &check),
            (copy, &save),
        ];
        let others = others
            .into_iter()
            .filter(|(path, _)| fs::exists(path).unwrap_or_default());
        let mut files: Vec<_> = others.map(|(path, data)| (path, data.clone())).collect();
        files.push((path.to_owned(), save));
        Some(files)
    }
}

fn with_end(path: &Path, end: &str) -> PathBuf {
    let mut name = OsString::from(path);
    name.push(end);
    name.into()
}
