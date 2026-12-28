//! How to make a file from the one of the game.

use serde::{Deserialize, Serialize};

use crate::plan::{AssetTarget, ContentRef, PlanError};

/// A stable selector for one entry inside a bounded archive.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ArchiveEntrySelector {
    /// Zero-based directory position. This is the only selector enabled until
    /// symbolic entry kinds have independent, documented mappings.
    Position(u32),
    /// Exact numeric kind and up-to-four-byte ASCII name.
    Named {
        /// Numeric entry kind recorded by the archive directory.
        kind: u16,
        /// Raw four-byte name, including zero padding.
        name: [u8; 4],
    },
    /// Exact portable file name in a BBS ARC directory.
    Name(String),
}

/// Independently implemented container formats understood by game adapters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ArchiveFormat {
    /// Version-one BAR directory and payload layout.
    BarV1,
    /// Version-one BAR initialized with the player motion-set header when absent.
    BarV1Player,
    /// Version-one BAR initialized with the raw motion-set header when absent.
    BarV1Raw,
    /// KH2 indexed IMGD image container.
    Imgz,
    /// Birth by Sleep inner ARC directory and payload layout.
    BbsArc,
}

/// Independently implemented structured list-table patch formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ListPatchKind {
    /// KH1 ARD fixed-size resource-name table.
    Kh1ArdResource,
    /// KH2 treasure table: type-3 header and fixed 12-byte records.
    Kh2Treasure,
    /// KH2 command table: type-2 header and fixed 48-byte records.
    Kh2Command,
    /// KH2 skeleton table: type-1 header and fixed 8-byte records.
    Kh2Skeleton,
    /// KH2 object-entry table: version/count header and fixed 96-byte records.
    Kh2ObjectEntry,
    /// KH2 localset table: version/count header and fixed 4-byte records.
    Kh2LocalSet,
    /// KH2 item and item-stat tables stored together in `03system.bin`.
    Kh2Item,
    /// KH2 shop, inventory, product, and valid-product tables in `03system.bin`.
    Kh2Shop,
    /// KH2 talk-message routing table stored in a world libretto BAR.
    Kh2Libretto,
    /// KH2 pause-menu selection table stored in `14mission.bin`.
    Kh2Selection,
    /// KH2 form and summon level table stored in `00battle.bin`.
    Kh2FormLevel,
    /// KH2 fixed enemy level-parameter table stored in `00battle.bin`.
    Kh2LevelParams,
    /// KH2 character level-up table stored in `00battle.bin`.
    Kh2LevelUp,
    /// KH2 event bonus-reward table stored in `00battle.bin`.
    Kh2Bonus,
    /// KH2 enemy prize/drop table stored in `00battle.bin`.
    Kh2Prize,
    /// KH2 world battle-level table stored in `00battle.bin`.
    Kh2BattleLevel,
    /// KH2 magic table stored in `00battle.bin`.
    Kh2Magic,
    /// KH2 limit table stored in `00battle.bin`.
    Kh2Limit,
    /// KH2 voice table stored in `00battle.bin`.
    Kh2Voice,
    /// KH2 enemy-parameter table stored in `00battle.bin`.
    Kh2EnemyParams,
    /// KH2 single-record system-parameter table stored inside `03system.bin`.
    Kh2SystemParams,
    /// KH2 attack-parameter table stored in `00battle.bin`.
    Kh2AttackParams,
    /// KH2 per-world sound environment and footstep table.
    Kh2SoundInfo,
    /// KH2 weapon-entity pointer and object-id table stored in `03system.bin`.
    Kh2Went,
    /// KH2 member and party-index table stored in `03system.bin`.
    Kh2Member,
    /// KH2 per-world area-information table stored in `03system.bin`.
    Kh2AreaInfo,
    /// KH2 localized place-name table stored in a world entry of a place BAR.
    Kh2Place,
    /// KH2 Final Mix puzzle-piece table stored in `15jigsaw.bin`.
    Kh2Jigsaw,
    /// KH2 movement-ability table stored in the nested `pref/fmab` route.
    Kh2Fmab,
    /// KH2 party-parameter table stored in the nested `pref/prty` route.
    Kh2PartyParams,
    /// KH2 player-parameter table stored in the `plrp` entry.
    Kh2PlayerParams,
    /// KH2 synthesis recipe table stored in the `reci` entry of `mixdata.bar`.
    Kh2SynthesisRecipe,
    /// KH2 synthesis condition table stored in the `cond` entry of `mixdata.bar`.
    Kh2SynthesisCondition,
    /// KH2 synthesis level table stored in the `leve` entry of `mixdata.bar`.
    Kh2SynthesisLevel,
}

/// Language column used by a declarative KH2 message patch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MessageLanguage {
    English,
    French,
    German,
    Italian,
    Spanish,
    Japanese,
}

/// Independently implemented structured message formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MessagePatchKind {
    /// KH2 system-message list using the selected language column.
    Kh2System { language: MessageLanguage },
}

/// One ordered mutation inside an archive recipe.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArchiveEntryRecipe {
    /// Entry selected from the unmodified parent archive.
    pub selector: ArchiveEntrySelector,
    /// Replacement or nested transformation applied to that entry.
    pub action: ArchiveEntryAction,
}

/// Leaf and recursive actions supported by the native recipe tree.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ArchiveEntryAction {
    /// Replace the selected entry with immutable package content.
    Replace(ContentRef),
    /// Replace the selected entry with another verified original game asset.
    CopyOriginal(AssetTarget),
    /// Apply one or more ordered declarative patches to a selected list entry.
    ListPatch {
        /// Binary table layout and patch schema.
        kind: ListPatchKind,
        /// Verified patches in low-to-high precedence order.
        patches: Vec<ContentRef>,
    },
    /// Apply ordered declarative text patches to a selected message-list entry.
    MessagePatch {
        /// Binary message layout and language column.
        kind: MessagePatchKind,
        /// Verified YAML patches in low-to-high precedence order.
        patches: Vec<ContentRef>,
    },
    /// Compile one verified declarative spawnpoint source for a type-12 entry.
    SpawnPoint {
        /// Verified spawnpoint YAML.
        source: ContentRef,
    },
    /// Apply ordered declarative patches to a KH2 area-script entry.
    AreaDataScript {
        /// Verified script sources in low-to-high precedence order.
        sources: Vec<ContentRef>,
    },
    /// Transform the selected entry as another bounded archive.
    Transform(Box<ArchiveRecipe>),
}

/// A bounded native recipe for rebuilding an archive without extracting it in full.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArchiveRecipe {
    /// Archive format owned and validated by the selected game adapter.
    pub format: ArchiveFormat,
    /// Entry mutations in author-declared order.
    pub entries: Vec<ArchiveEntryRecipe>,
}

impl ArchiveRecipe {
    /// Returns the conservative sum of immutable leaf payload sizes.
    pub fn required_staging_bytes(&self) -> Result<u64, PlanError> {
        fn action_size(action: &ArchiveEntryAction) -> Result<u64, PlanError> {
            match action {
                ArchiveEntryAction::Replace(content) => Ok(content.size),
                ArchiveEntryAction::CopyOriginal(_) => Ok(0),
                ArchiveEntryAction::ListPatch { patches, .. } => {
                    patches.iter().try_fold(0_u64, |total, patch| {
                        total
                            .checked_add(patch.size)
                            .ok_or(PlanError::StagingSizeOverflow)
                    })
                }
                ArchiveEntryAction::MessagePatch { patches, .. } => {
                    patches.iter().try_fold(0_u64, |total, patch| {
                        total
                            .checked_add(patch.size)
                            .ok_or(PlanError::StagingSizeOverflow)
                    })
                }
                ArchiveEntryAction::SpawnPoint { source } => Ok(source.size),
                ArchiveEntryAction::AreaDataScript { sources } => {
                    sources.iter().try_fold(0_u64, |total, source| {
                        total
                            .checked_add(source.size)
                            .ok_or(PlanError::StagingSizeOverflow)
                    })
                }
                ArchiveEntryAction::Transform(recipe) => recipe.required_staging_bytes(),
            }
        }

        self.entries.iter().try_fold(0_u64, |total, entry| {
            total
                .checked_add(action_size(&entry.action)?)
                .ok_or(PlanError::StagingSizeOverflow)
        })
    }
}
