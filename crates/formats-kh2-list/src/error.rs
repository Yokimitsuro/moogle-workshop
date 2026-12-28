//! What can be wrong in a table or in its patch.

use thiserror::Error;

/// Failure while validating or patching a documented list table.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum ListPatchError {
    #[error("list table exceeds the bounded size limit")]
    TableTooLarge,
    #[error("list patch exceeds the bounded size limit")]
    PatchTooLarge,
    #[error("invalid treasure table: {0}")]
    InvalidTable(&'static str),
    #[error("invalid treasure patch: {0}")]
    InvalidPatch(String),
    #[error("invalid object-entry table: {0}")]
    InvalidObjectTable(&'static str),
    #[error(
        "invalid object-entry table: header declares {count} records ({expected} aligned bytes), but the decoded asset contains {actual} bytes"
    )]
    InvalidObjectTableLength {
        count: usize,
        expected: usize,
        actual: usize,
    },
    #[error("invalid object-entry patch: {0}")]
    InvalidObjectPatch(String),
    #[error("invalid localset table: {0}")]
    InvalidLocalSetTable(&'static str),
    #[error("invalid localset patch: {0}")]
    InvalidLocalSetPatch(String),
    #[error("invalid item table: {0}")]
    InvalidItemTable(&'static str),
    #[error("invalid item patch: {0}")]
    InvalidItemPatch(String),
    #[error("invalid libretto table: {0}")]
    InvalidLibrettoTable(&'static str),
    #[error("invalid libretto patch: {0}")]
    InvalidLibrettoPatch(String),
    #[error("invalid shop table: {0}")]
    InvalidShopTable(&'static str),
    #[error("invalid shop patch: {0}")]
    InvalidShopPatch(String),
    #[error("invalid command table: {0}")]
    InvalidCommandTable(&'static str),
    #[error("invalid command patch: {0}")]
    InvalidCommandPatch(String),
    #[error("invalid skeleton table: {0}")]
    InvalidSkeletonTable(&'static str),
    #[error("invalid skeleton patch: {0}")]
    InvalidSkeletonPatch(String),
    #[error("invalid selection table: {0}")]
    InvalidSelectionTable(&'static str),
    #[error("invalid selection patch: {0}")]
    InvalidSelectionPatch(String),
    #[error("invalid form-level table: {0}")]
    InvalidFormLevelTable(&'static str),
    #[error("invalid form-level patch: {0}")]
    InvalidFormLevelPatch(String),
    #[error("invalid level-parameter table: {0}")]
    InvalidLevelParamsTable(&'static str),
    #[error("invalid level-parameter patch: {0}")]
    InvalidLevelParamsPatch(String),
    #[error("invalid level-up table: {0}")]
    InvalidLevelUpTable(&'static str),
    #[error("invalid level-up patch: {0}")]
    InvalidLevelUpPatch(String),
    #[error("invalid bonus table: {0}")]
    InvalidBonusTable(&'static str),
    #[error("invalid bonus patch: {0}")]
    InvalidBonusPatch(String),
    #[error("invalid prize table: {0}")]
    InvalidPrizeTable(&'static str),
    #[error("invalid prize patch: {0}")]
    InvalidPrizePatch(String),
    #[error("invalid battle-level table: {0}")]
    InvalidBattleLevelTable(&'static str),
    #[error("invalid battle-level patch: {0}")]
    InvalidBattleLevelPatch(String),
    #[error("invalid magic table: {0}")]
    InvalidMagicTable(&'static str),
    #[error("invalid magic patch: {0}")]
    InvalidMagicPatch(String),
    #[error("invalid limit table: {0}")]
    InvalidLimitTable(&'static str),
    #[error("invalid limit patch: {0}")]
    InvalidLimitPatch(String),
    #[error("invalid voice table: {0}")]
    InvalidVoiceTable(&'static str),
    #[error("invalid voice patch: {0}")]
    InvalidVoicePatch(String),
    #[error("invalid enemy-parameter table: {0}")]
    InvalidEnemyTable(&'static str),
    #[error("invalid enemy-parameter patch: {0}")]
    InvalidEnemyPatch(String),
    #[error("invalid system-parameter table: {0}")]
    InvalidSystemTable(&'static str),
    #[error("invalid system-parameter patch: {0}")]
    InvalidSystemPatch(String),
    #[error("invalid attack-parameter table: {0}")]
    InvalidAttackTable(&'static str),
    #[error("invalid attack-parameter patch: {0}")]
    InvalidAttackPatch(String),
    #[error("invalid sound-info table: {0}")]
    InvalidSoundInfoTable(&'static str),
    #[error("invalid sound-info patch: {0}")]
    InvalidSoundInfoPatch(String),
    #[error("invalid WENT table: {0}")]
    InvalidWentTable(&'static str),
    #[error("invalid WENT patch: {0}")]
    InvalidWentPatch(String),
    #[error("invalid member table: {0}")]
    InvalidMemberTable(&'static str),
    #[error("invalid member-table patch: {0}")]
    InvalidMemberPatch(String),
    #[error("invalid area-info table: {0}")]
    InvalidAreaInfoTable(&'static str),
    #[error("invalid area-info patch: {0}")]
    InvalidAreaInfoPatch(String),
    #[error("invalid place table: {0}")]
    InvalidPlaceTable(&'static str),
    #[error("invalid place patch: {0}")]
    InvalidPlacePatch(String),
    #[error("invalid jigsaw table: {0}")]
    InvalidJigsawTable(&'static str),
    #[error("invalid jigsaw patch: {0}")]
    InvalidJigsawPatch(String),
    #[error("invalid movement-ability table: {0}")]
    InvalidFmabTable(&'static str),
    #[error("invalid movement-ability patch: {0}")]
    InvalidFmabPatch(String),
    #[error("invalid party-parameter table: {0}")]
    InvalidPartyParamsTable(&'static str),
    #[error("invalid party-parameter patch: {0}")]
    InvalidPartyParamsPatch(String),
    #[error("invalid player-parameter table: {0}")]
    InvalidPlayerParamsTable(&'static str),
    #[error("invalid player-parameter patch: {0}")]
    InvalidPlayerParamsPatch(String),
    #[error("invalid synthesis table: {0}")]
    InvalidSynthesisTable(&'static str),
    #[error("invalid synthesis patch: {0}")]
    InvalidSynthesisPatch(String),
    #[error("list patch cancelled")]
    Cancelled,
}
