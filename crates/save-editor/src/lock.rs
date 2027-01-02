//! On a computer, two games lock their saves with the number of the account of the player. A save
//! of someone else, or of a console, only works there after it is locked again.

use aes::Aes256;
use aes::cipher::generic_array::GenericArray;
use aes::cipher::{BlockDecrypt as _, BlockEncrypt as _, KeyInit as _};
use md5::{Digest as _, Md5};
use std::path::Path;

const BLOCK: usize = 16;
/// What goes after the save: how many zeros were added to it, and its MD5.
pub(crate) const TAIL: usize = 1 + 16;
/// The letters that a key can have.
const LETTERS: &[u8; 90] =
    b"ABCDE!#$%&FGHIJ012345KLMNOPqrstuvwxyzQRSTUVWXYZ6789abcdefgh},.<>ijklmnop()=~|-^+*;:[]{/?_@";
/// Some saves of KH III in Epic Games have this one. The others have the one of the player.
const EPIC: &str = "1638";

/// What is different in each game.
pub(crate) struct Maker {
    /// How a save starts when it is open.
    start: &'static [u8],
    mask: &'static [u8; 32],
    /// What the game adds to the number of the account.
    ends: &'static [&'static str],
}

pub(crate) const KH02: Maker = Maker {
    start: b"SAVE",
    mask: b"u&nDPi-Mi5qpMkm)fcT4vqHYDTMh&t8z",
    ends: &["1", "0"],
};
pub(crate) const KH3: Maker = Maker {
    start: b"S@vE",
    mask: b"hN96q4X9f%BCURBV&pMT4kcvqTMhHYD&",
    ends: &[""],
};

/// The ones that could have locked a file. Each account has a folder with its number.
#[derive(Debug, Clone)]
pub(crate) struct Accounts(Vec<String>);

impl Accounts {
    pub(crate) fn of(path: &Path) -> Self {
        let folders = path.components().rev();
        let folders = folders.filter_map(|folder| folder.as_os_str().to_str());
        Self(folders.chain([EPIC]).map(str::to_owned).collect())
    }

    pub(crate) fn names(&self) -> impl Iterator<Item = &str> {
        self.0.iter().map(String::as_str)
    }
}

#[derive(Debug, Clone)]
pub(crate) struct Lock(Box<Aes256>);

impl Lock {
    pub(crate) fn new(maker: &Maker, account: &str) -> Self {
        let account = account.as_bytes();
        let numbers = account.iter().cycle().skip(1);
        let letters = maker.mask.iter().zip(numbers);
        let key = letters.map(|(mask, number)| LETTERS[usize::from(mask ^ number) % LETTERS.len()]);
        Self(Box::new(Aes256::new(&key.collect())))
    }

    /// The one of the account that opens these bytes, that are the first ones of a file.
    pub(crate) fn find(maker: &Maker, first: &[u8], accounts: &Accounts) -> Option<Self> {
        let first = first.get(..BLOCK)?;
        let names = accounts.0.iter().flat_map(|account| {
            let ends = maker.ends.iter();
            ends.map(move |end| format!("{account}{end}"))
        });
        names
            .map(|name| Self::new(maker, &name))
            .find(|lock| lock.open_start(first).starts_with(maker.start))
    }

    /// Without looking at whether it is complete.
    pub(crate) fn open_start(&self, start: &[u8]) -> Vec<u8> {
        let mut save = start.to_vec();
        for block in save.as_chunks_mut::<BLOCK>().0 {
            self.0.decrypt_block(GenericArray::from_mut_slice(block));
        }
        save
    }

    /// `None` when something is damaged.
    pub(crate) fn open(&self, bytes: &[u8]) -> Option<Vec<u8>> {
        let (save, tail) = bytes.split_at_checked(bytes.len().checked_sub(TAIL)?)?;
        let mut save = self.open_start(save);
        save.truncate(save.len().checked_sub(usize::from(tail[0]))?);
        (Md5::digest(&save)[..] == tail[1..]).then_some(save)
    }

    pub(crate) fn close(&self, save: &[u8]) -> Vec<u8> {
        let zeros = save.len().next_multiple_of(BLOCK) - save.len();
        let mut bytes = save.to_vec();
        bytes.resize(save.len() + zeros, 0);
        for block in bytes.as_chunks_mut::<BLOCK>().0 {
            self.0.encrypt_block(GenericArray::from_mut_slice(block));
        }
        // It is less than a block.
        bytes.extend(u8::try_from(zeros));
        bytes.extend(Md5::digest(save));
        bytes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_key_of_kh3_is_the_one_that_is_public() {
        // The people who studied the format gave this pair, for an account of nobody.
        let lock = Lock::new(&KH3, "76561190000000000");
        let closed = lock.close(&[0; BLOCK]);
        let public = [
            0x21, 0xA0, 0x96, 0x68, 0x4E, 0x79, 0xFD, 0xD3, 0x09, 0x7D, 0xF4, 0x81, 0xC9, 0x16,
            0x00, 0xD8,
        ];
        assert_eq!(closed[..BLOCK], public);
    }

    #[test]
    fn a_save_opens_only_in_the_folder_of_its_account() {
        let save = b"S@vE and what the player did";
        let closed = Lock::new(&KH3, "1234").close(save);
        assert_eq!(closed.len(), 32 + TAIL);
        let find = |path: &str| Lock::find(&KH3, &closed, &Accounts::of(Path::new(path)));
        let lock = find("Documents/Steam/1234/SaveGames/slot1.bin").unwrap();
        assert_eq!(lock.open(&closed).unwrap(), save);
        assert!(find("Documents/Steam/5678/slot1.bin").is_none());

        let mut damaged = closed.clone();
        damaged[20] ^= 1;
        assert!(lock.open(&damaged).is_none());
        assert!(lock.open(&closed[..9]).is_none());
        let epic = Lock::new(&KH3, EPIC).close(save);
        assert!(Lock::find(&KH3, &epic, &Accounts::of(Path::new("slot1.bin"))).is_some());
    }
}
