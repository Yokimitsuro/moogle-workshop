//! What the two games of Nintendo DS have in common. Each save starts with a mark and the check of
//! the rest, and the game keeps two copies of it, in case the console turns off while it saves.

use sha1::{Digest as _, Sha1};

use crate::bytes::{part, put};

const CHECK: usize = 4;
/// Where the save itself starts, after the mark and the check.
pub(super) const START: usize = 0x18;

/// Where the first save of a cartridge is.
pub(crate) const FIRST: usize = 0x20;
/// A place with nothing starts with this many zeros.
pub(crate) const EMPTY: usize = 0x20;
/// What the chip of a cartridge has.
const CHIP: usize = 0x1_0000;

/// How one of the games keeps its saves.
#[derive(Debug)]
pub(crate) struct Ds {
    /// The cartridge has it four times at the start.
    pub(crate) title: &'static [u8; 8],
    /// The saves do not have a name, so they get one that is like the ones of the other games.
    pub(crate) name: &'static str,
    pub(crate) mark: [u8; 4],
    /// Without the empty room at the end.
    pub(crate) length: usize,
    /// How much there is from one copy to the next one.
    pub(crate) room: usize,
    pub(crate) slots: u16,
}

pub(crate) const DAYS: Ds = Ds {
    title: b"KH358DAY",
    name: "DAYS-",
    mark: [0xA6, 0x92, 0xF5, 0xC8],
    length: START + 0x1CAC,
    room: 0x2018,
    slots: 3,
};

pub(crate) const RECODED: Ds = Ds {
    title: b"KHRECODE",
    name: "RECODED-",
    mark: [0xA3, 0x93, 0xF7, 0xC3],
    length: START + 0x3760,
    room: 0x3C18,
    slots: 2,
};

pub(crate) const ALL: [&Ds; 2] = [&DAYS, &RECODED];

impl Ds {
    fn check(&self, save: &[u8]) -> Option<[u8; 20]> {
        let data = part(save, START, self.length - START)?;
        Some(Sha1::digest(data).into())
    }

    pub(crate) fn is_right(&self, save: &[u8]) -> bool {
        let check = self.check(save);
        save.starts_with(&self.mark)
            && check.is_some_and(|check| part(save, CHECK, check.len()) == Some(&check))
    }

    pub(super) fn seal(&self, save: &mut [u8]) -> Option<()> {
        let check = self.check(save)?;
        put(save, CHECK, &check)
    }

    /// The game uses the second copy only when the first one is damaged.
    pub(crate) fn needs_second(&self, first: &[u8], second: &[u8]) -> bool {
        !self.is_right(first) && self.is_right(second)
    }

    /// A file with only one save, as the one of Days for PC has after the third one.
    pub(crate) fn of_pair(file: &[u8]) -> Option<(&'static Self, &[u8])> {
        ALL.into_iter().find_map(|game| {
            let (first, second) = file.split_at_checked(game.room)?;
            let needs_second = game.needs_second(first, second);
            let save = if needs_second { second } else { first };
            (second.len() == game.room && save.starts_with(&game.mark)).then_some((game, save))
        })
    }

    /// A whole cartridge where this is the only save. Any emulator can open it.
    pub(super) fn cartridge(&self, save: &[u8]) -> Option<Vec<u8>> {
        let mut file = vec![0xFF; CHIP];
        put(&mut file, 0, &self.title.repeat(4))?;
        for copy in 0..usize::from(self.slots) * 2 {
            let save = if copy < 2 { save } else { &[0; EMPTY] };
            put(&mut file, FIRST + copy * self.room, save)?;
        }
        Some(file)
    }
}
