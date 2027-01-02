//! Knows what a file of a save is by looking inside. The name does not matter, because each
//! console gives it another one.

use serde::{Deserialize, Serialize};

use crate::bytes::{size_at, u32_at};
use crate::games::kh1::Kh1;
use crate::games::kh3::Kh3;
use crate::games::{Game, bbs, com, days, ddd, ds, kh1, kh02, kh2, kh3, melody, recoded, recom};

/// The saves of the same kind are the same in every console that has them. `First` is a game as it was
/// before Final Mix.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    Kh1,
    Kh1First,
    ReCom,
    /// The saves of Sora, in the one of Game Boy Advance.
    Com,
    ComRiku,
    Kh2,
    /// The one of America and Europe.
    Kh2First,
    Kh2Japan,
    Bbs,
    BbsFirst,
    Ddd,
    /// The one of Nintendo 3DS keeps its things in other places.
    Ddd3ds,
    Kh02,
    Kh3,
    /// The game has another version there.
    Kh3Ps4,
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
    /// Nobody knows where this version has its things.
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
    pub(crate) const ALL: [Self; 18] = [
        Self::Kh1,
        Self::Kh1First,
        Self::ReCom,
        Self::Com,
        Self::ComRiku,
        Self::Kh2,
        Self::Kh2First,
        Self::Kh2Japan,
        Self::Bbs,
        Self::BbsFirst,
        Self::Ddd,
        Self::Ddd3ds,
        Self::Kh02,
        Self::Kh3,
        Self::Kh3Ps4,
        Self::Melody,
        Self::Days,
        Self::Recoded,
    ];

    pub(crate) fn game(self) -> &'static dyn Game {
        match self {
            Self::Kh1 => &kh1::FINAL_MIX,
            Self::Kh1First => &kh1::FIRST,
            Self::ReCom => &recom::ReCom,
            Self::Com => &com::SORA,
            Self::ComRiku => &com::RIKU,
            Self::Kh2 => &kh2::FINAL_MIX,
            Self::Kh2First => &kh2::FIRST,
            Self::Kh2Japan => &kh2::JAPAN,
            Self::Bbs => &bbs::FINAL_MIX,
            Self::BbsFirst => &bbs::FIRST,
            Self::Ddd => &ddd::COMPUTER,
            Self::Ddd3ds => &ddd::NINTENDO_3DS,
            Self::Kh02 => &kh02::Kh02,
            Self::Kh3 => &kh3::LAST,
            Self::Kh3Ps4 => &kh3::PLAYSTATION_4,
            Self::Melody => &melody::Melody,
            Self::Days => &days::Days,
            Self::Recoded => &recoded::Recoded,
        }
    }

    /// The ones that have a small file next to each save.
    pub(crate) fn kh1(self) -> Option<&'static Kh1> {
        match self {
            Self::Kh1 => Some(&kh1::FINAL_MIX),
            Self::Kh1First => Some(&kh1::FIRST),
            _ => None,
        }
    }

    pub(crate) fn kh3(self) -> Option<&'static Kh3> {
        match self {
            Self::Kh3 => Some(&kh3::LAST),
            Self::Kh3Ps4 => Some(&kh3::PLAYSTATION_4),
            _ => None,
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
        b"KH2J" | b"KH2U" | b"KH2E" => {
            let versions = [
                (Kind::Kh2, &kh2::FINAL_MIX),
                (Kind::Kh2First, &kh2::FIRST),
                (Kind::Kh2Japan, &kh2::JAPAN),
            ];
            let mut versions = versions.into_iter();
            let (kind, _) = versions.find(|(_, version)| version.is_version_of(data))?;
            checked(kind, kh2::is_right(data))
        }
        b"BBSD" => {
            let versions = [(Kind::Bbs, &bbs::FINAL_MIX), (Kind::BbsFirst, &bbs::FIRST)];
            let mut versions = versions.into_iter();
            match versions.find(|(_, version)| version.is_version_of(data)) {
                Some((kind, version)) => checked(kind, version.is_right(data)),
                None => Some(Bad(Kind::Bbs, OtherVersion)),
            }
        }
        b"SOMD" if data.len() >= 0x16000 => match data.get(4)? {
            0x14 => Some(Slot(Kind::Ddd)),
            0x10 => Some(Slot(Kind::Ddd3ds)),
            _ => Some(Bad(Kind::Ddd, OtherVersion)),
        },
        melody::MARK => Some(Slot(Kind::Melody)),
        melody::OTHER_MARK => Some(Bad(Kind::Melody, OtherVersion)),
        start if *start == ds::DAYS.mark => checked(Kind::Days, ds::DAYS.is_right(data)),
        start if *start == ds::RECODED.mark => checked(Kind::Recoded, ds::RECODED.is_right(data)),
        b"S@vE" if kh3::is_settings(data) => None,
        b"S@vE" => {
            let versions = [(Kind::Kh3, &kh3::LAST), (Kind::Kh3Ps4, &kh3::PLAYSTATION_4)];
            let mut versions = versions.into_iter();
            let version = versions.find(|(_, version)| version.is_version_of(data));
            Some(version.map_or(Bad(Kind::Kh3, OtherVersion), |(kind, _)| Slot(kind)))
        }
        // These ones do not have letters. The length has to be the exact one.
        _ if data.len() == kh1::LENGTH => {
            let mut versions = [Kind::Kh1, Kind::Kh1First].into_iter();
            let is_of = |kind: &Kind| kind.kh1().is_some_and(|game| game.version == start);
            versions.find(is_of).map(Slot)
        }
        _ if com::SORA.is_version_of(data) => checked(Kind::Com, com::SORA.is_right(data)),
        _ if com::RIKU.is_version_of(data) => checked(Kind::ComRiku, com::RIKU.is_right(data)),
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
