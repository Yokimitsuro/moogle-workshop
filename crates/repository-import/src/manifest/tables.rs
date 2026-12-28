//! Names of the game tables in a `mod.yml` and in our packages.

/// The synthesis tables of KH2.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NativeSynthesisPatchKind {
    Recipe,
    Condition,
    Level,
}

/// The other data tables of KH2.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NativeListPatchKind {
    Treasure,
    Command,
    Skeleton,
    ObjectEntry,
    LocalSet,
    Item,
    Shop,
    Libretto,
    Selection,
    FormLevel,
    LevelParams,
    LevelUp,
    Bonus,
    Prize,
    BattleLevel,
    Magic,
    Limit,
    Voice,
    EnemyParams,
    SystemParams,
    AttackParams,
    SoundInfo,
    Went,
    Member,
    AreaInfo,
    Place,
    Jigsaw,
    Fmab,
    PartyParams,
    PlayerParams,
}

/// The languages of the KH2 texts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NativeMessageLanguage {
    En,
    Fr,
    Gr,
    It,
    Sp,
    Jp,
}

impl NativeListPatchKind {
    /// Reads the `type` of a list patch.
    pub(super) fn parse(kind: &str) -> Option<Self> {
        Some(match kind.to_ascii_lowercase().as_str() {
            "trsr" => Self::Treasure,
            "cmd" => Self::Command,
            "sklt" => Self::Skeleton,
            "objentry" => Self::ObjectEntry,
            "localset" => Self::LocalSet,
            "item" => Self::Item,
            "shop" => Self::Shop,
            "libretto" => Self::Libretto,
            "slct" => Self::Selection,
            "fmlv" => Self::FormLevel,
            "lvpm" => Self::LevelParams,
            "lvup" => Self::LevelUp,
            "bons" => Self::Bonus,
            "przt" => Self::Prize,
            "btlv" => Self::BattleLevel,
            "magc" => Self::Magic,
            "limt" => Self::Limit,
            "vtbl" => Self::Voice,
            "enmp" => Self::EnemyParams,
            "sstm" => Self::SystemParams,
            "atkp" => Self::AttackParams,
            "soundinfo" => Self::SoundInfo,
            "went" => Self::Went,
            "memt" => Self::Member,
            "arif" => Self::AreaInfo,
            "place" => Self::Place,
            "jigsaw" => Self::Jigsaw,
            "fmab" => Self::Fmab,
            "prty" => Self::PartyParams,
            "plrp" => Self::PlayerParams,
            _ => return None,
        })
    }

    pub(crate) fn package_name(self) -> &'static str {
        match self {
            Self::Treasure => "kh2_treasure",
            Self::Command => "kh2_command",
            Self::Skeleton => "kh2_skeleton",
            Self::ObjectEntry => "kh2_object_entry",
            Self::LocalSet => "kh2_local_set",
            Self::Item => "kh2_item",
            Self::Shop => "kh2_shop",
            Self::Libretto => "kh2_libretto",
            Self::Selection => "kh2_selection",
            Self::FormLevel => "kh2_form_level",
            Self::LevelParams => "kh2_level_params",
            Self::LevelUp => "kh2_level_up",
            Self::Bonus => "kh2_bonus",
            Self::Prize => "kh2_prize",
            Self::BattleLevel => "kh2_battle_level",
            Self::Magic => "kh2_magic",
            Self::Limit => "kh2_limit",
            Self::Voice => "kh2_voice",
            Self::EnemyParams => "kh2_enemy_params",
            Self::SystemParams => "kh2_system_params",
            Self::AttackParams => "kh2_attack_params",
            Self::SoundInfo => "kh2_sound_info",
            Self::Went => "kh2_went",
            Self::Member => "kh2_member",
            Self::AreaInfo => "kh2_area_info",
            Self::Place => "kh2_place",
            Self::Jigsaw => "kh2_jigsaw",
            Self::Fmab => "kh2_fmab",
            Self::PartyParams => "kh2_party_params",
            Self::PlayerParams => "kh2_player_params",
        }
    }
}

impl NativeSynthesisPatchKind {
    /// Reads the `type` of a synthesis patch.
    pub(super) fn parse(kind: &str) -> Option<Self> {
        Some(match kind.to_ascii_lowercase().as_str() {
            "recipe" => Self::Recipe,
            "condition" => Self::Condition,
            "level" => Self::Level,
            _ => return None,
        })
    }

    /// The table with this name inside `mixdata.bar`.
    pub(super) fn from_entry_name(name: &str) -> Option<Self> {
        Some(match name.to_ascii_lowercase().as_str() {
            "reci" => Self::Recipe,
            "cond" => Self::Condition,
            "leve" => Self::Level,
            _ => return None,
        })
    }

    pub(crate) fn package_name(self) -> &'static str {
        match self {
            Self::Recipe => "recipe",
            Self::Condition => "condition",
            Self::Level => "level",
        }
    }

    /// The name used when the table is a file of its own.
    pub(crate) fn root_package_name(self) -> &'static str {
        match self {
            Self::Recipe => "kh2_synthesis_recipe",
            Self::Condition => "kh2_synthesis_condition",
            Self::Level => "kh2_synthesis_level",
        }
    }
}

impl NativeMessageLanguage {
    pub(super) fn parse(language: &str) -> Option<Self> {
        Some(match language.to_ascii_lowercase().as_str() {
            "en" => Self::En,
            "fr" => Self::Fr,
            "gr" | "de" => Self::Gr,
            "it" => Self::It,
            "sp" | "es" => Self::Sp,
            "jp" | "ja" => Self::Jp,
            _ => return None,
        })
    }

    pub(crate) fn package_name(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Fr => "fr",
            Self::Gr => "gr",
            Self::It => "it",
            Self::Sp => "sp",
            Self::Jp => "jp",
        }
    }
}
