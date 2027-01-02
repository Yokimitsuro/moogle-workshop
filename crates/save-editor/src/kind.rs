//! Knows what a file of a save is by looking inside. The name does not matter, because each
//! console gives it another one.

use serde::{Deserialize, Serialize};
use std::ops::RangeInclusive;

use crate::bytes::{size_at, u32_at};
use crate::games::{bbs, ds, kh1, kh02, kh2, kh3, melody, recom};

/// The saves of the same kind are the same in every console that has them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    Kh1,
    ReCom,
    Kh2,
    Bbs,
    Ddd,
    /// The one of Nintendo 3DS keeps its things in other places.
    Ddd3ds,
    Kh02,
    Kh3,
    Melody,
    Days,
    Recoded,
}

/// Why a save can be seen but not used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Problem {
    /// Its own check says that it is not complete.
    Damaged,
    /// Such as the first version of a game, when the computer has Final Mix.
    OtherVersion,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Content {
    Slot(Kind),
    Bad(Kind, Problem),
    /// What the list of KH1 says about a slot.
    Kh1Preview,
}

impl Kind {
    pub(crate) const ALL: [Self; 11] = [
        Self::Kh1,
        Self::ReCom,
        Self::Kh2,
        Self::Bbs,
        Self::Ddd,
        Self::Ddd3ds,
        Self::Kh02,
        Self::Kh3,
        Self::Melody,
        Self::Days,
        Self::Recoded,
    ];

    /// The game in the catalog of the application.
    pub(crate) fn game(self) -> &'static str {
        match self {
            Self::Kh1 => "kh1-final-mix",
            Self::ReCom => "kh-re-chain-of-memories",
            Self::Kh2 => "kh2-final-mix",
            Self::Bbs => "kh-birth-by-sleep-final-mix",
            Self::Ddd | Self::Ddd3ds => "kh-dream-drop-distance-hd",
            Self::Kh02 => "kh-0.2-birth-by-sleep",
            Self::Kh3 => "kh3-remind",
            Self::Melody => "kh-melody-of-memory",
            Self::Days => "kh-358-2-days",
            Self::Recoded => "kh-recoded",
        }
    }

    /// The numbers that a new slot can have in its name. None when nobody knows them.
    pub(crate) fn numbers(self) -> Option<RangeInclusive<u16>> {
        match self {
            Self::Kh1 | Self::ReCom | Self::Bbs | Self::Kh02 => Some(1..=99),
            Self::Kh2 => Some(0..=98),
            Self::Days => Some(1..=ds::DAYS.slots),
            Self::Recoded => Some(1..=ds::RECODED.slots),
            Self::Ddd | Self::Ddd3ds | Self::Kh3 | Self::Melody => None,
        }
    }

    /// The number that the player sees in the game.
    pub(crate) fn shown(self, number: u16) -> u16 {
        number + u16::from(self == Self::Kh2)
    }

    /// The room that there is for each slot.
    pub(crate) fn room(self) -> usize {
        match self {
            Self::Kh1 => 0x16C40,
            Self::ReCom => 0x3A30,
            Self::Kh2 => 0x10FC0,
            Self::Bbs => 0x13C00,
            Self::Ddd | Self::Ddd3ds => 0x16600,
            Self::Kh02 => kh02::LENGTH,
            Self::Kh3 => kh3::LENGTH,
            Self::Days => ds::DAYS.room,
            Self::Recoded => ds::RECODED.room,
            // Each one has its own.
            Self::Melody => 0,
        }
    }

    /// How long a new slot is.
    pub(crate) fn length(self) -> usize {
        match self {
            Self::Kh1 => kh1::LENGTH,
            Self::ReCom => recom::LENGTH,
            Self::Kh2 => kh2::LENGTH,
            Self::Bbs => 0x12000,
            Self::Ddd | Self::Ddd3ds => 0x16600,
            Self::Kh02 => kh02::LENGTH,
            Self::Kh3 => kh3::LENGTH,
            Self::Days => ds::DAYS.length,
            Self::Recoded => ds::RECODED.length,
            // Each one has its own.
            Self::Melody => 0,
        }
    }
}

/// `None` when it is not a slot of these games, such as their settings. The start of a save of KH III
/// is enough.
pub(crate) fn recognize(data: &[u8]) -> Option<Content> {
    use Content::{Bad, Slot};
    use Problem::OtherVersion;
    let checked = |kind, is_right: bool| {
        Some(if is_right {
            Slot(kind)
        } else {
            Bad(kind, Problem::Damaged)
        })
    };
    let start = u32_at(data, 0)?;
    match &start.to_le_bytes() {
        b"KHSQ" if data.len() == kh1::PREVIEW_LENGTH => Some(Content::Kh1Preview),
        b"KH2J" | b"KH2U" | b"KH2E" => match data.len() {
            kh2::LENGTH => checked(Kind::Kh2, kh2::is_right(data)),
            kh2::FIRST_LENGTH => Some(Bad(Kind::Kh2, OtherVersion)),
            _ => None,
        },
        b"BBSD" if !bbs::is_final_mix(data) => Some(Bad(Kind::Bbs, OtherVersion)),
        b"BBSD" => checked(Kind::Bbs, bbs::is_right(data)),
        b"SOMD" if data.len() >= 0x16000 => match data.get(4)? {
            0x14 => Some(Slot(Kind::Ddd)),
            0x10 => Some(Slot(Kind::Ddd3ds)),
            _ => Some(Bad(Kind::Ddd, OtherVersion)),
        },
        melody::MARK => Some(Slot(Kind::Melody)),
        melody::OTHER_MARK => Some(Bad(Kind::Melody, OtherVersion)),
        start if *start == ds::DAYS.mark => checked(Kind::Days, ds::DAYS.is_right(data)),
        start if *start == ds::RECODED.mark => checked(Kind::Recoded, ds::RECODED.is_right(data)),
        b"S@vE" => match kh3::version(data)? {
            kh3::Version::Last => Some(Slot(Kind::Kh3)),
            kh3::Version::Other => Some(Bad(Kind::Kh3, OtherVersion)),
            kh3::Version::Settings => None,
        },
        // These ones do not have letters. The length has to be the exact one.
        _ if data.len() == kh1::LENGTH => match start {
            5 => Some(Slot(Kind::Kh1)),
            4 => Some(Bad(Kind::Kh1, OtherVersion)),
            _ => None,
        },
        _ if kh02::is_used(data) => Some(Slot(Kind::Kh02)),
        _ if data.len() == recom::LENGTH => match (start, size_at(data, 8)?) {
            (recom::VERSION, recom::CHECKED) => checked(Kind::ReCom, recom::is_right(data)),
            // The right ones of PlayStation 3 are like the others when they get here.
            (start, _) if start == recom::VERSION.swap_bytes() => checked(Kind::ReCom, false),
            _ => None,
        },
        _ => None,
    }
}
