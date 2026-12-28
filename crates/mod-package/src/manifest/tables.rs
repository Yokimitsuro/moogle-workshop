//! Names of the game tables and languages, as they are written in a package.

use moogle_domain::{ListPatchKind, MessageLanguage, MessagePatchKind};
use serde::Deserialize;

/// Structured list-table formats available to native recipes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ListPatchKindSpec {
    /// KH1 ARD fixed-size resource-name table.
    Kh1ArdResource,
    /// KH2 treasure table.
    Kh2Treasure,
    /// KH2 command table.
    Kh2Command,
    /// KH2 skeleton table.
    Kh2Skeleton,
    /// KH2 object-entry table.
    Kh2ObjectEntry,
    /// KH2 localset table.
    Kh2LocalSet,
    /// KH2 item and item-stat tables.
    Kh2Item,
    /// KH2 shop, inventory, product, and valid-product tables.
    Kh2Shop,
    /// KH2 talk-message routing table.
    Kh2Libretto,
    /// KH2 pause-menu selection table.
    Kh2Selection,
    /// KH2 form and summon level table.
    Kh2FormLevel,
    /// KH2 fixed enemy level-parameter table.
    Kh2LevelParams,
    /// KH2 character level-up table.
    Kh2LevelUp,
    /// KH2 event bonus-reward table.
    Kh2Bonus,
    /// KH2 enemy prize/drop table.
    Kh2Prize,
    /// KH2 world battle-level table.
    Kh2BattleLevel,
    /// KH2 magic table.
    Kh2Magic,
    /// KH2 limit table.
    Kh2Limit,
    /// KH2 voice table.
    Kh2Voice,
    /// KH2 enemy-parameter table.
    Kh2EnemyParams,
    /// KH2 single-record system-parameter table.
    Kh2SystemParams,
    /// KH2 attack-parameter table.
    Kh2AttackParams,
    /// KH2 per-world sound and footstep table.
    Kh2SoundInfo,
    /// KH2 weapon-entity table.
    Kh2Went,
    /// KH2 member and party-index table.
    Kh2Member,
    /// KH2 per-world area-information table.
    Kh2AreaInfo,
    /// KH2 localized place-name table.
    Kh2Place,
    /// KH2 Final Mix puzzle-piece table.
    Kh2Jigsaw,
    /// KH2 movement-ability table.
    Kh2Fmab,
    /// KH2 party-parameter table.
    Kh2PartyParams,
    /// KH2 player-parameter table.
    Kh2PlayerParams,
    /// KH2 synthesis recipe table.
    Kh2SynthesisRecipe,
    /// KH2 synthesis condition table.
    Kh2SynthesisCondition,
    /// KH2 synthesis level table.
    Kh2SynthesisLevel,
}

/// Message formats available to native recipes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MessagePatchFormatSpec {
    Kh2System,
}

/// Language columns accepted by a message patch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MessageLanguageSpec {
    En,
    Fr,
    Gr,
    It,
    Sp,
    Jp,
}

/// Synthesis tables accepted by a legacy-compatible synthesis patch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SynthesisPatchFormatSpec {
    Recipe,
    Condition,
    Level,
}

impl From<ListPatchKindSpec> for ListPatchKind {
    fn from(table: ListPatchKindSpec) -> Self {
        match table {
            ListPatchKindSpec::Kh1ArdResource => Self::Kh1ArdResource,
            ListPatchKindSpec::Kh2Treasure => Self::Kh2Treasure,
            ListPatchKindSpec::Kh2Command => Self::Kh2Command,
            ListPatchKindSpec::Kh2Skeleton => Self::Kh2Skeleton,
            ListPatchKindSpec::Kh2ObjectEntry => Self::Kh2ObjectEntry,
            ListPatchKindSpec::Kh2LocalSet => Self::Kh2LocalSet,
            ListPatchKindSpec::Kh2Item => Self::Kh2Item,
            ListPatchKindSpec::Kh2Shop => Self::Kh2Shop,
            ListPatchKindSpec::Kh2Libretto => Self::Kh2Libretto,
            ListPatchKindSpec::Kh2Selection => Self::Kh2Selection,
            ListPatchKindSpec::Kh2FormLevel => Self::Kh2FormLevel,
            ListPatchKindSpec::Kh2LevelParams => Self::Kh2LevelParams,
            ListPatchKindSpec::Kh2LevelUp => Self::Kh2LevelUp,
            ListPatchKindSpec::Kh2Bonus => Self::Kh2Bonus,
            ListPatchKindSpec::Kh2Prize => Self::Kh2Prize,
            ListPatchKindSpec::Kh2BattleLevel => Self::Kh2BattleLevel,
            ListPatchKindSpec::Kh2Magic => Self::Kh2Magic,
            ListPatchKindSpec::Kh2Limit => Self::Kh2Limit,
            ListPatchKindSpec::Kh2Voice => Self::Kh2Voice,
            ListPatchKindSpec::Kh2EnemyParams => Self::Kh2EnemyParams,
            ListPatchKindSpec::Kh2SystemParams => Self::Kh2SystemParams,
            ListPatchKindSpec::Kh2AttackParams => Self::Kh2AttackParams,
            ListPatchKindSpec::Kh2SoundInfo => Self::Kh2SoundInfo,
            ListPatchKindSpec::Kh2Went => Self::Kh2Went,
            ListPatchKindSpec::Kh2Member => Self::Kh2Member,
            ListPatchKindSpec::Kh2AreaInfo => Self::Kh2AreaInfo,
            ListPatchKindSpec::Kh2Place => Self::Kh2Place,
            ListPatchKindSpec::Kh2Jigsaw => Self::Kh2Jigsaw,
            ListPatchKindSpec::Kh2Fmab => Self::Kh2Fmab,
            ListPatchKindSpec::Kh2PartyParams => Self::Kh2PartyParams,
            ListPatchKindSpec::Kh2PlayerParams => Self::Kh2PlayerParams,
            ListPatchKindSpec::Kh2SynthesisRecipe => Self::Kh2SynthesisRecipe,
            ListPatchKindSpec::Kh2SynthesisCondition => Self::Kh2SynthesisCondition,
            ListPatchKindSpec::Kh2SynthesisLevel => Self::Kh2SynthesisLevel,
        }
    }
}

impl From<SynthesisPatchFormatSpec> for ListPatchKind {
    fn from(table: SynthesisPatchFormatSpec) -> Self {
        match table {
            SynthesisPatchFormatSpec::Recipe => Self::Kh2SynthesisRecipe,
            SynthesisPatchFormatSpec::Condition => Self::Kh2SynthesisCondition,
            SynthesisPatchFormatSpec::Level => Self::Kh2SynthesisLevel,
        }
    }
}

impl MessagePatchFormatSpec {
    pub(super) fn to_domain(self, language: MessageLanguageSpec) -> MessagePatchKind {
        let language = match language {
            MessageLanguageSpec::En => MessageLanguage::English,
            MessageLanguageSpec::Fr => MessageLanguage::French,
            MessageLanguageSpec::Gr => MessageLanguage::German,
            MessageLanguageSpec::It => MessageLanguage::Italian,
            MessageLanguageSpec::Sp => MessageLanguage::Spanish,
            MessageLanguageSpec::Jp => MessageLanguage::Japanese,
        };
        match self {
            Self::Kh2System => MessagePatchKind::Kh2System { language },
        }
    }
}
