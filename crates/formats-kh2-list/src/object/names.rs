//! Names that a patch can use instead of numbers.

use serde::Deserialize;

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(super) enum ObjectType {
    Player,
    Friend,
    Npc,
    Boss,
    Zako,
    Weapon,
    #[serde(rename = "E_WEAPON")]
    EWeapon,
    Sp,
    #[serde(rename = "F_OBJ")]
    FObj,
    Btlnpc,
    Treasure,
    Submenu,
    #[serde(rename = "L_BOSS")]
    LBoss,
    #[serde(rename = "G_OBJ")]
    GObj,
    Memo,
    Rtn,
    Minigame,
    Worldmap,
    Prizebox,
    Summon,
    Shop,
    #[serde(rename = "L_ZAKO")]
    LZako,
    Masseffect,
    #[serde(rename = "E_OBJ")]
    EObj,
    Jigsaw,
}

impl ObjectType {
    pub(super) fn value(self) -> u8 {
        match self {
            Self::Player => 0,
            Self::Friend => 1,
            Self::Npc => 2,
            Self::Boss => 3,
            Self::Zako => 4,
            Self::Weapon => 5,
            Self::EWeapon => 6,
            Self::Sp => 7,
            Self::FObj => 8,
            Self::Btlnpc => 9,
            Self::Treasure => 10,
            Self::Submenu => 11,
            Self::LBoss => 12,
            Self::GObj => 13,
            Self::Memo => 14,
            Self::Rtn => 15,
            Self::Minigame => 16,
            Self::Worldmap => 17,
            Self::Prizebox => 18,
            Self::Summon => 19,
            Self::Shop => 20,
            Self::LZako => 21,
            Self::Masseffect => 22,
            Self::EObj => 23,
            Self::Jigsaw => 24,
        }
    }
}

#[derive(Debug, Clone, Copy, Deserialize)]
pub(super) enum ObjectTargetType {
    M,
    S,
    L,
}

impl ObjectTargetType {
    pub(super) fn value(self) -> u8 {
        match self {
            Self::M => 0,
            Self::S => 1,
            Self::L => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, Deserialize)]
pub(super) enum ObjectShadowSize {
    #[serde(rename = "NoShadow")]
    None,
    #[serde(rename = "SmallShadow")]
    Small,
    #[serde(rename = "MiddleShadow")]
    Middle,
    #[serde(rename = "LargeShadow")]
    Large,
    #[serde(rename = "SmallMovingShadow")]
    SmallMoving,
    #[serde(rename = "MiddleMovingShadow")]
    MiddleMoving,
    #[serde(rename = "LargeMovingShadow")]
    LargeMoving,
}

impl ObjectShadowSize {
    pub(super) fn value(self) -> u8 {
        match self {
            Self::None => 0,
            Self::Small => 1,
            Self::Middle => 2,
            Self::Large => 3,
            Self::SmallMoving => 4,
            Self::MiddleMoving => 5,
            Self::LargeMoving => 6,
        }
    }
}

#[derive(Debug, Clone, Copy, Deserialize)]
pub(super) enum ObjectForm {
    SoraRoxasDefault,
    ValorForm,
    WisdomForm,
    LimitForm,
    MasterForm,
    FinalForm,
    AntiForm,
    LionSora,
    AtlanticaSora,
    CarpetSora,
    RoxasDualWield,
    Default,
    CubeCardForm,
}

impl ObjectForm {
    pub(super) fn value(self) -> u8 {
        match self {
            Self::SoraRoxasDefault => 0,
            Self::ValorForm => 1,
            Self::WisdomForm => 2,
            Self::LimitForm => 3,
            Self::MasterForm => 4,
            Self::FinalForm => 5,
            Self::AntiForm => 6,
            Self::LionSora => 7,
            Self::AtlanticaSora => 8,
            Self::CarpetSora => 9,
            Self::RoxasDualWield => 10,
            Self::Default => 11,
            Self::CubeCardForm => 12,
        }
    }
}
