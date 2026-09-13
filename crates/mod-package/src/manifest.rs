use crate::{FORMAT_VERSION, MIN_FORMAT_VERSION, ManifestError, PackageLimits};
use moogle_domain::{
    ArchiveEntryAction, ArchiveEntryRecipe, ArchiveEntrySelector, ArchiveFormat, ArchiveRecipe,
    AssetKey, AssetNamespace, AssetPartition, AssetTarget, ContentRef, Digest, EditionId, GameId,
    ListPatchKind, MessageLanguage, MessagePatchKind, ModId, PatchAction, StoreId, VirtualPath,
};
use semver::{Version, VersionReq};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

/// Top-level package manifest.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModManifest {
    /// Manifest schema version.
    pub format_version: u32,
    /// Stable package identity.
    pub id: ModId,
    /// User-facing title.
    pub name: String,
    /// Semantic package version.
    pub version: Version,
    /// Display names of package authors.
    pub authors: Vec<String>,
    /// Optional package description.
    #[serde(default)]
    pub description: Option<String>,
    /// Optional SPDX license expression or user-facing license identifier.
    #[serde(default)]
    pub license: Option<String>,
    /// Other packages required by this package.
    #[serde(default)]
    pub dependencies: Vec<DependencySpec>,
    /// Packages known to be incompatible.
    #[serde(default)]
    pub conflicts: Vec<ConflictSpec>,
    /// Game-specific alternatives contained in this package.
    pub variants: Vec<VariantManifest>,
}

/// Semantic dependency on another mod.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DependencySpec {
    /// Required mod identity.
    pub id: ModId,
    /// Accepted versions.
    pub requirement: VersionReq,
    /// Whether users may explicitly opt out.
    #[serde(default)]
    pub optional: bool,
}

/// Declared incompatibility with another mod.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConflictSpec {
    /// Conflicting mod identity.
    pub id: ModId,
    /// Conflicting versions. Defaults to all versions.
    #[serde(default = "any_version")]
    pub requirement: VersionReq,
}

fn any_version() -> VersionReq {
    VersionReq::STAR
}

/// One game, edition, store, and build alternative.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VariantManifest {
    /// Stable identifier local to the package.
    pub id: String,
    /// Games this variant may target.
    pub games: Vec<GameId>,
    /// Compatible editions; empty means adapter-determined.
    #[serde(default)]
    pub editions: Vec<EditionId>,
    /// Compatible stores or emulator distributions; empty means adapter-determined.
    #[serde(default)]
    pub stores: Vec<StoreId>,
    /// Exact adapter-defined build fingerprints; empty means adapter validation decides.
    #[serde(default)]
    pub builds: Vec<String>,
    /// Ordered declarative operations that are always part of the variant.
    #[serde(default)]
    pub operations: Vec<OperationSpec>,
    /// User-selectable operation groups, disabled until a profile enables them.
    #[serde(default)]
    pub optional_groups: Vec<OptionalOperationGroup>,
}

/// One independently selectable set of operations in a package variant.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OptionalOperationGroup {
    /// Stable identifier local to the variant.
    pub id: String,
    /// Concise user-facing label.
    pub name: String,
    /// Ordered operations enabled together by the profile.
    pub operations: Vec<OperationSpec>,
}

/// Declarative operation encoded in a manifest.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum OperationSpec {
    /// Replace an existing asset.
    Replace {
        /// Game asset to replace.
        target: TargetSpec,
        /// Package-relative source under `content/`.
        source: VirtualPath,
        /// Expected uncompressed size.
        size: u64,
        /// Expected SHA-256 digest.
        sha256: Digest,
        /// Whether a missing target should skip only this operation.
        #[serde(default)]
        if_target_exists: bool,
    },
    /// Replace an asset with another original logical game asset.
    CopyOriginal {
        /// Game asset to replace.
        target: TargetSpec,
        /// Original logical game asset to copy.
        source: TargetSpec,
        /// Whether a missing target should skip only this operation.
        #[serde(default)]
        if_target_exists: bool,
    },
    /// Add an asset to a container that explicitly supports extension.
    Add {
        /// Game asset to add.
        target: TargetSpec,
        /// Package-relative source under `content/`.
        source: VirtualPath,
        /// Expected uncompressed size.
        size: u64,
        /// Expected SHA-256 digest.
        sha256: Digest,
        /// Whether a missing target should skip only this operation.
        #[serde(default)]
        if_target_exists: bool,
    },
    /// Remove an asset when the selected adapter supports it.
    Remove {
        /// Game asset to remove.
        target: TargetSpec,
        /// Whether a missing target should skip only this operation.
        #[serde(default)]
        if_target_exists: bool,
    },
    /// Patch an existing root list table using a verified declarative source.
    ListPatch {
        /// Game list asset to patch.
        target: TargetSpec,
        /// Independently implemented table layout.
        table: ListPatchKindSpec,
        /// Package-relative patch under `content/`.
        source: VirtualPath,
        /// Expected uncompressed patch size.
        size: u64,
        /// Expected SHA-256 patch digest.
        sha256: Digest,
        /// Whether a missing target should skip only this operation.
        #[serde(default)]
        if_target_exists: bool,
    },
    /// Apply ordered declarative patches to one root list table.
    ListPatchSet {
        /// Game list asset to patch.
        target: TargetSpec,
        /// Independently implemented table layout.
        table: ListPatchKindSpec,
        /// Verified sources in low-to-high precedence order.
        sources: Vec<ArchiveContentSpec>,
        /// Whether a missing target should skip only this operation.
        #[serde(default)]
        if_target_exists: bool,
    },
    /// Rebuild an existing archive using a bounded native recipe.
    Transform {
        /// Game asset containing the outer archive.
        target: TargetSpec,
        /// Recursive recipe interpreted by the selected adapter.
        recipe: ArchiveRecipeSpec,
        /// Whether a missing target should skip only this operation.
        #[serde(default)]
        if_target_exists: bool,
    },
}

/// A native recursive archive recipe encoded in a package manifest.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArchiveRecipeSpec {
    /// Independently implemented archive format.
    pub format: ArchiveFormatSpec,
    /// Ordered entry mutations.
    pub entries: Vec<ArchiveEntryRecipeSpec>,
}

/// Archive formats available to declarative package recipes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArchiveFormatSpec {
    /// Version-one BAR directory and payload layout.
    BarV1,
    /// Version-one BAR created with the player motion-set header when absent.
    BarV1Player,
    /// Version-one BAR created with the raw motion-set header when absent.
    BarV1Raw,
    /// KH2 indexed IMGD image container.
    Imgz,
    /// Birth by Sleep inner ARC directory and payload layout.
    BbsArc,
}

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

/// One selected entry and its requested action.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArchiveEntryRecipeSpec {
    /// Stable selector evaluated against the original parent archive.
    pub selector: ArchiveSelectorSpec,
    /// Leaf replacement or nested transformation.
    pub action: ArchiveEntryActionSpec,
}

/// One verified declarative source used by a multi-source archive action.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArchiveContentSpec {
    pub source: VirtualPath,
    pub size: u64,
    pub sha256: Digest,
}

/// Strict entry selectors for native archive recipes.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(tag = "by", rename_all = "snake_case", deny_unknown_fields)]
pub enum ArchiveSelectorSpec {
    /// Zero-based directory position.
    Position { position: u32 },
    /// Exact numeric kind and one-to-four-byte ASCII name.
    Named { kind: u16, name: String },
    /// Exact portable file name in a BBS ARC directory.
    Name { name: String },
}

/// Strict actions inside an archive recipe.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum ArchiveEntryActionSpec {
    /// Replace the selected entry with immutable package content.
    Replace {
        source: VirtualPath,
        size: u64,
        sha256: Digest,
    },
    /// Replace the selected entry with another original logical game asset.
    CopyOriginal { source: TargetSpec },
    /// Patch a selected structured list using one verified declarative source.
    ListPatch {
        table: ListPatchKindSpec,
        source: VirtualPath,
        size: u64,
        sha256: Digest,
    },
    /// Patch a selected message list using one verified declarative source.
    MessagePatch {
        format: MessagePatchFormatSpec,
        language: MessageLanguageSpec,
        source: VirtualPath,
        size: u64,
        sha256: Digest,
    },
    /// Compile a declarative KH2 spawnpoint source.
    SpawnPoint {
        source: VirtualPath,
        size: u64,
        sha256: Digest,
    },
    /// Patch a KH2 area-script entry while preserving undeclared programs.
    AreaDataScript { sources: Vec<ArchiveContentSpec> },
    /// Apply ordered declarative patches to one KH2 synthesis table.
    SynthesisPatch {
        format: SynthesisPatchFormatSpec,
        sources: Vec<ArchiveContentSpec>,
    },
    /// Interpret the selected entry as another bounded archive.
    Transform { recipe: Box<ArchiveRecipeSpec> },
}

impl ArchiveRecipeSpec {
    fn to_domain(&self, package: &ModId) -> ArchiveRecipe {
        ArchiveRecipe {
            format: match self.format {
                ArchiveFormatSpec::BarV1 => ArchiveFormat::BarV1,
                ArchiveFormatSpec::BarV1Player => ArchiveFormat::BarV1Player,
                ArchiveFormatSpec::BarV1Raw => ArchiveFormat::BarV1Raw,
                ArchiveFormatSpec::Imgz => ArchiveFormat::Imgz,
                ArchiveFormatSpec::BbsArc => ArchiveFormat::BbsArc,
            },
            entries: self
                .entries
                .iter()
                .map(|entry| ArchiveEntryRecipe {
                    selector: entry.selector.to_domain(),
                    action: entry.action.to_domain(package),
                })
                .collect(),
        }
    }

    fn collect_content<'a>(&'a self, output: &mut Vec<(&'a VirtualPath, u64, Digest)>) {
        for entry in &self.entries {
            match &entry.action {
                ArchiveEntryActionSpec::Replace {
                    source,
                    size,
                    sha256,
                }
                | ArchiveEntryActionSpec::ListPatch {
                    source,
                    size,
                    sha256,
                    ..
                }
                | ArchiveEntryActionSpec::MessagePatch {
                    source,
                    size,
                    sha256,
                    ..
                }
                | ArchiveEntryActionSpec::SpawnPoint {
                    source,
                    size,
                    sha256,
                } => {
                    output.push((source, *size, *sha256));
                }
                ArchiveEntryActionSpec::CopyOriginal { .. } => {}
                ArchiveEntryActionSpec::AreaDataScript { sources } => {
                    output.extend(
                        sources
                            .iter()
                            .map(|source| (&source.source, source.size, source.sha256)),
                    );
                }
                ArchiveEntryActionSpec::SynthesisPatch { sources, .. } => {
                    output.extend(
                        sources
                            .iter()
                            .map(|source| (&source.source, source.size, source.sha256)),
                    );
                }
                ArchiveEntryActionSpec::Transform { recipe } => recipe.collect_content(output),
            }
        }
    }
}

impl ArchiveSelectorSpec {
    fn to_domain(&self) -> ArchiveEntrySelector {
        match self {
            Self::Position { position } => ArchiveEntrySelector::Position(*position),
            Self::Named { kind, name } => {
                let mut bytes = [0; 4];
                bytes[..name.len()].copy_from_slice(name.as_bytes());
                ArchiveEntrySelector::Named {
                    kind: *kind,
                    name: bytes,
                }
            }
            Self::Name { name } => ArchiveEntrySelector::Name(name.clone()),
        }
    }
}

impl ArchiveEntryActionSpec {
    fn to_domain(&self, package: &ModId) -> ArchiveEntryAction {
        match self {
            Self::Replace {
                source,
                size,
                sha256,
            } => ArchiveEntryAction::Replace(ContentRef {
                package: package.clone(),
                path: source.clone(),
                size: *size,
                digest: *sha256,
            }),
            Self::CopyOriginal { source } => ArchiveEntryAction::CopyOriginal(source.to_domain()),
            Self::ListPatch {
                table,
                source,
                size,
                sha256,
            } => ArchiveEntryAction::ListPatch {
                kind: match table {
                    ListPatchKindSpec::Kh1ArdResource => ListPatchKind::Kh1ArdResource,
                    ListPatchKindSpec::Kh2Treasure => ListPatchKind::Kh2Treasure,
                    ListPatchKindSpec::Kh2Command => ListPatchKind::Kh2Command,
                    ListPatchKindSpec::Kh2Skeleton => ListPatchKind::Kh2Skeleton,
                    ListPatchKindSpec::Kh2ObjectEntry => ListPatchKind::Kh2ObjectEntry,
                    ListPatchKindSpec::Kh2LocalSet => ListPatchKind::Kh2LocalSet,
                    ListPatchKindSpec::Kh2Item => ListPatchKind::Kh2Item,
                    ListPatchKindSpec::Kh2Shop => ListPatchKind::Kh2Shop,
                    ListPatchKindSpec::Kh2Libretto => ListPatchKind::Kh2Libretto,
                    ListPatchKindSpec::Kh2Selection => ListPatchKind::Kh2Selection,
                    ListPatchKindSpec::Kh2FormLevel => ListPatchKind::Kh2FormLevel,
                    ListPatchKindSpec::Kh2LevelParams => ListPatchKind::Kh2LevelParams,
                    ListPatchKindSpec::Kh2LevelUp => ListPatchKind::Kh2LevelUp,
                    ListPatchKindSpec::Kh2Bonus => ListPatchKind::Kh2Bonus,
                    ListPatchKindSpec::Kh2Prize => ListPatchKind::Kh2Prize,
                    ListPatchKindSpec::Kh2BattleLevel => ListPatchKind::Kh2BattleLevel,
                    ListPatchKindSpec::Kh2Magic => ListPatchKind::Kh2Magic,
                    ListPatchKindSpec::Kh2Limit => ListPatchKind::Kh2Limit,
                    ListPatchKindSpec::Kh2Voice => ListPatchKind::Kh2Voice,
                    ListPatchKindSpec::Kh2EnemyParams => ListPatchKind::Kh2EnemyParams,
                    ListPatchKindSpec::Kh2SystemParams => ListPatchKind::Kh2SystemParams,
                    ListPatchKindSpec::Kh2AttackParams => ListPatchKind::Kh2AttackParams,
                    ListPatchKindSpec::Kh2SoundInfo => ListPatchKind::Kh2SoundInfo,
                    ListPatchKindSpec::Kh2Went => ListPatchKind::Kh2Went,
                    ListPatchKindSpec::Kh2Member => ListPatchKind::Kh2Member,
                    ListPatchKindSpec::Kh2AreaInfo => ListPatchKind::Kh2AreaInfo,
                    ListPatchKindSpec::Kh2Place => ListPatchKind::Kh2Place,
                    ListPatchKindSpec::Kh2Jigsaw => ListPatchKind::Kh2Jigsaw,
                    ListPatchKindSpec::Kh2Fmab => ListPatchKind::Kh2Fmab,
                    ListPatchKindSpec::Kh2PartyParams => ListPatchKind::Kh2PartyParams,
                    ListPatchKindSpec::Kh2PlayerParams => ListPatchKind::Kh2PlayerParams,
                    ListPatchKindSpec::Kh2SynthesisRecipe => ListPatchKind::Kh2SynthesisRecipe,
                    ListPatchKindSpec::Kh2SynthesisCondition => {
                        ListPatchKind::Kh2SynthesisCondition
                    }
                    ListPatchKindSpec::Kh2SynthesisLevel => ListPatchKind::Kh2SynthesisLevel,
                },
                patches: vec![ContentRef {
                    package: package.clone(),
                    path: source.clone(),
                    size: *size,
                    digest: *sha256,
                }],
            },
            Self::MessagePatch {
                format,
                language,
                source,
                size,
                sha256,
            } => ArchiveEntryAction::MessagePatch {
                kind: match format {
                    MessagePatchFormatSpec::Kh2System => MessagePatchKind::Kh2System {
                        language: match language {
                            MessageLanguageSpec::En => MessageLanguage::English,
                            MessageLanguageSpec::Fr => MessageLanguage::French,
                            MessageLanguageSpec::Gr => MessageLanguage::German,
                            MessageLanguageSpec::It => MessageLanguage::Italian,
                            MessageLanguageSpec::Sp => MessageLanguage::Spanish,
                            MessageLanguageSpec::Jp => MessageLanguage::Japanese,
                        },
                    },
                },
                patches: vec![ContentRef {
                    package: package.clone(),
                    path: source.clone(),
                    size: *size,
                    digest: *sha256,
                }],
            },
            Self::SpawnPoint {
                source,
                size,
                sha256,
            } => ArchiveEntryAction::SpawnPoint {
                source: ContentRef {
                    package: package.clone(),
                    path: source.clone(),
                    size: *size,
                    digest: *sha256,
                },
            },
            Self::AreaDataScript { sources } => ArchiveEntryAction::AreaDataScript {
                sources: sources
                    .iter()
                    .map(|source| ContentRef {
                        package: package.clone(),
                        path: source.source.clone(),
                        size: source.size,
                        digest: source.sha256,
                    })
                    .collect(),
            },
            Self::SynthesisPatch { format, sources } => ArchiveEntryAction::ListPatch {
                kind: match format {
                    SynthesisPatchFormatSpec::Recipe => ListPatchKind::Kh2SynthesisRecipe,
                    SynthesisPatchFormatSpec::Condition => ListPatchKind::Kh2SynthesisCondition,
                    SynthesisPatchFormatSpec::Level => ListPatchKind::Kh2SynthesisLevel,
                },
                patches: sources
                    .iter()
                    .map(|source| ContentRef {
                        package: package.clone(),
                        path: source.source.clone(),
                        size: source.size,
                        digest: source.sha256,
                    })
                    .collect(),
            },
            Self::Transform { recipe } => {
                ArchiveEntryAction::Transform(Box::new(recipe.to_domain(package)))
            }
        }
    }
}

impl OperationSpec {
    /// Converts the manifest target into the game-independent domain target.
    #[must_use]
    pub fn target(&self) -> AssetTarget {
        match self {
            Self::Replace { target, .. }
            | Self::CopyOriginal { target, .. }
            | Self::Add { target, .. }
            | Self::Remove { target, .. }
            | Self::ListPatch { target, .. }
            | Self::ListPatchSet { target, .. }
            | Self::Transform { target, .. } => target.to_domain(),
        }
    }

    /// Converts the manifest action into the game-independent domain action.
    #[must_use]
    pub fn action(&self, package: &ModId) -> PatchAction {
        match self {
            Self::Replace {
                source,
                size,
                sha256,
                ..
            } => PatchAction::Replace(ContentRef {
                package: package.clone(),
                path: source.clone(),
                size: *size,
                digest: *sha256,
            }),
            Self::CopyOriginal { source, .. } => PatchAction::CopyOriginal(source.to_domain()),
            Self::Add {
                source,
                size,
                sha256,
                ..
            } => PatchAction::Add(ContentRef {
                package: package.clone(),
                path: source.clone(),
                size: *size,
                digest: *sha256,
            }),
            Self::Remove { .. } => PatchAction::Remove,
            Self::ListPatch {
                table,
                source,
                size,
                sha256,
                ..
            } => PatchAction::ListPatch {
                kind: match table {
                    ListPatchKindSpec::Kh1ArdResource => ListPatchKind::Kh1ArdResource,
                    ListPatchKindSpec::Kh2Treasure => ListPatchKind::Kh2Treasure,
                    ListPatchKindSpec::Kh2Command => ListPatchKind::Kh2Command,
                    ListPatchKindSpec::Kh2Skeleton => ListPatchKind::Kh2Skeleton,
                    ListPatchKindSpec::Kh2ObjectEntry => ListPatchKind::Kh2ObjectEntry,
                    ListPatchKindSpec::Kh2LocalSet => ListPatchKind::Kh2LocalSet,
                    ListPatchKindSpec::Kh2Item => ListPatchKind::Kh2Item,
                    ListPatchKindSpec::Kh2Shop => ListPatchKind::Kh2Shop,
                    ListPatchKindSpec::Kh2Libretto => ListPatchKind::Kh2Libretto,
                    ListPatchKindSpec::Kh2Selection => ListPatchKind::Kh2Selection,
                    ListPatchKindSpec::Kh2FormLevel => ListPatchKind::Kh2FormLevel,
                    ListPatchKindSpec::Kh2LevelParams => ListPatchKind::Kh2LevelParams,
                    ListPatchKindSpec::Kh2LevelUp => ListPatchKind::Kh2LevelUp,
                    ListPatchKindSpec::Kh2Bonus => ListPatchKind::Kh2Bonus,
                    ListPatchKindSpec::Kh2Prize => ListPatchKind::Kh2Prize,
                    ListPatchKindSpec::Kh2BattleLevel => ListPatchKind::Kh2BattleLevel,
                    ListPatchKindSpec::Kh2Magic => ListPatchKind::Kh2Magic,
                    ListPatchKindSpec::Kh2Limit => ListPatchKind::Kh2Limit,
                    ListPatchKindSpec::Kh2Voice => ListPatchKind::Kh2Voice,
                    ListPatchKindSpec::Kh2EnemyParams => ListPatchKind::Kh2EnemyParams,
                    ListPatchKindSpec::Kh2SystemParams => ListPatchKind::Kh2SystemParams,
                    ListPatchKindSpec::Kh2AttackParams => ListPatchKind::Kh2AttackParams,
                    ListPatchKindSpec::Kh2SoundInfo => ListPatchKind::Kh2SoundInfo,
                    ListPatchKindSpec::Kh2Went => ListPatchKind::Kh2Went,
                    ListPatchKindSpec::Kh2Member => ListPatchKind::Kh2Member,
                    ListPatchKindSpec::Kh2AreaInfo => ListPatchKind::Kh2AreaInfo,
                    ListPatchKindSpec::Kh2Place => ListPatchKind::Kh2Place,
                    ListPatchKindSpec::Kh2Jigsaw => ListPatchKind::Kh2Jigsaw,
                    ListPatchKindSpec::Kh2Fmab => ListPatchKind::Kh2Fmab,
                    ListPatchKindSpec::Kh2PartyParams => ListPatchKind::Kh2PartyParams,
                    ListPatchKindSpec::Kh2PlayerParams => ListPatchKind::Kh2PlayerParams,
                    ListPatchKindSpec::Kh2SynthesisRecipe => ListPatchKind::Kh2SynthesisRecipe,
                    ListPatchKindSpec::Kh2SynthesisCondition => {
                        ListPatchKind::Kh2SynthesisCondition
                    }
                    ListPatchKindSpec::Kh2SynthesisLevel => ListPatchKind::Kh2SynthesisLevel,
                },
                patches: vec![ContentRef {
                    package: package.clone(),
                    path: source.clone(),
                    size: *size,
                    digest: *sha256,
                }],
            },
            Self::ListPatchSet { table, sources, .. } => PatchAction::ListPatch {
                kind: match table {
                    ListPatchKindSpec::Kh1ArdResource => ListPatchKind::Kh1ArdResource,
                    ListPatchKindSpec::Kh2Treasure => ListPatchKind::Kh2Treasure,
                    ListPatchKindSpec::Kh2Command => ListPatchKind::Kh2Command,
                    ListPatchKindSpec::Kh2Skeleton => ListPatchKind::Kh2Skeleton,
                    ListPatchKindSpec::Kh2ObjectEntry => ListPatchKind::Kh2ObjectEntry,
                    ListPatchKindSpec::Kh2LocalSet => ListPatchKind::Kh2LocalSet,
                    ListPatchKindSpec::Kh2Item => ListPatchKind::Kh2Item,
                    ListPatchKindSpec::Kh2Shop => ListPatchKind::Kh2Shop,
                    ListPatchKindSpec::Kh2Libretto => ListPatchKind::Kh2Libretto,
                    ListPatchKindSpec::Kh2Selection => ListPatchKind::Kh2Selection,
                    ListPatchKindSpec::Kh2FormLevel => ListPatchKind::Kh2FormLevel,
                    ListPatchKindSpec::Kh2LevelParams => ListPatchKind::Kh2LevelParams,
                    ListPatchKindSpec::Kh2LevelUp => ListPatchKind::Kh2LevelUp,
                    ListPatchKindSpec::Kh2Bonus => ListPatchKind::Kh2Bonus,
                    ListPatchKindSpec::Kh2Prize => ListPatchKind::Kh2Prize,
                    ListPatchKindSpec::Kh2BattleLevel => ListPatchKind::Kh2BattleLevel,
                    ListPatchKindSpec::Kh2Magic => ListPatchKind::Kh2Magic,
                    ListPatchKindSpec::Kh2Limit => ListPatchKind::Kh2Limit,
                    ListPatchKindSpec::Kh2Voice => ListPatchKind::Kh2Voice,
                    ListPatchKindSpec::Kh2EnemyParams => ListPatchKind::Kh2EnemyParams,
                    ListPatchKindSpec::Kh2SystemParams => ListPatchKind::Kh2SystemParams,
                    ListPatchKindSpec::Kh2AttackParams => ListPatchKind::Kh2AttackParams,
                    ListPatchKindSpec::Kh2SoundInfo => ListPatchKind::Kh2SoundInfo,
                    ListPatchKindSpec::Kh2Went => ListPatchKind::Kh2Went,
                    ListPatchKindSpec::Kh2Member => ListPatchKind::Kh2Member,
                    ListPatchKindSpec::Kh2AreaInfo => ListPatchKind::Kh2AreaInfo,
                    ListPatchKindSpec::Kh2Place => ListPatchKind::Kh2Place,
                    ListPatchKindSpec::Kh2Jigsaw => ListPatchKind::Kh2Jigsaw,
                    ListPatchKindSpec::Kh2Fmab => ListPatchKind::Kh2Fmab,
                    ListPatchKindSpec::Kh2PartyParams => ListPatchKind::Kh2PartyParams,
                    ListPatchKindSpec::Kh2PlayerParams => ListPatchKind::Kh2PlayerParams,
                    ListPatchKindSpec::Kh2SynthesisRecipe => ListPatchKind::Kh2SynthesisRecipe,
                    ListPatchKindSpec::Kh2SynthesisCondition => {
                        ListPatchKind::Kh2SynthesisCondition
                    }
                    ListPatchKindSpec::Kh2SynthesisLevel => ListPatchKind::Kh2SynthesisLevel,
                },
                patches: sources
                    .iter()
                    .map(|source| ContentRef {
                        package: package.clone(),
                        path: source.source.clone(),
                        size: source.size,
                        digest: source.sha256,
                    })
                    .collect(),
            },
            Self::Transform { recipe, .. } => PatchAction::Transform(recipe.to_domain(package)),
        }
    }

    /// Returns whether an absent installation target skips this operation.
    #[must_use]
    pub const fn target_is_optional(&self) -> bool {
        match self {
            Self::Replace {
                if_target_exists, ..
            }
            | Self::CopyOriginal {
                if_target_exists, ..
            }
            | Self::Add {
                if_target_exists, ..
            }
            | Self::Remove {
                if_target_exists, ..
            }
            | Self::ListPatch {
                if_target_exists, ..
            }
            | Self::ListPatchSet {
                if_target_exists, ..
            }
            | Self::Transform {
                if_target_exists, ..
            } => *if_target_exists,
        }
    }

    pub(crate) fn content(&self) -> Vec<(&VirtualPath, u64, Digest)> {
        match self {
            Self::Replace {
                source,
                size,
                sha256,
                ..
            }
            | Self::Add {
                source,
                size,
                sha256,
                ..
            }
            | Self::ListPatch {
                source,
                size,
                sha256,
                ..
            } => vec![(source, *size, *sha256)],
            Self::ListPatchSet { sources, .. } => sources
                .iter()
                .map(|source| (&source.source, source.size, source.sha256))
                .collect(),
            Self::Remove { .. } | Self::CopyOriginal { .. } => Vec::new(),
            Self::Transform { recipe, .. } => {
                let mut content = Vec::new();
                recipe.collect_content(&mut content);
                content
            }
        }
    }
}

/// A target encoded either as a virtual path or an adapter-owned opaque key.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(untagged)]
pub enum TargetSpec {
    /// Named virtual game path.
    Path(PathTarget),
    /// Hashed or otherwise opaque adapter key.
    Opaque(OpaqueTarget),
}

impl TargetSpec {
    fn to_domain(&self) -> AssetTarget {
        match self {
            Self::Path(target) => match &target.partition {
                Some(partition) => AssetTarget::PartitionedPath {
                    partition: partition.clone(),
                    path: target.path.clone(),
                },
                None => AssetTarget::Path(target.path.clone()),
            },
            Self::Opaque(target) => AssetTarget::Opaque {
                namespace: target.namespace.clone(),
                key: target.key.clone(),
            },
        }
    }
}

/// Path-based target fields.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PathTarget {
    /// Virtual path inside the game namespace.
    pub path: VirtualPath,
    /// Optional adapter-owned storage partition used to disambiguate the path.
    #[serde(default)]
    pub partition: Option<AssetPartition>,
}

/// Opaque target fields.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpaqueTarget {
    /// Adapter-owned meaning of the key.
    pub namespace: AssetNamespace,
    /// Opaque value, such as a path hash.
    pub key: AssetKey,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ContentExpectation {
    pub(crate) size: u64,
    pub(crate) digest: Digest,
}

pub(crate) fn validate_manifest(
    manifest: &ModManifest,
    limits: &PackageLimits,
) -> Result<BTreeMap<VirtualPath, ContentExpectation>, ManifestError> {
    if !(MIN_FORMAT_VERSION..=FORMAT_VERSION).contains(&manifest.format_version) {
        return Err(ManifestError::UnsupportedVersion(manifest.format_version));
    }
    validate_display_text("name", &manifest.name, 256)?;
    if manifest.authors.is_empty() {
        return Err(ManifestError::MissingAuthors);
    }
    for author in &manifest.authors {
        validate_display_text("author", author, 256)?;
    }
    if manifest.variants.is_empty() {
        return Err(ManifestError::MissingVariants);
    }

    let mut dependency_ids = BTreeSet::new();
    for dependency in &manifest.dependencies {
        if dependency.id == manifest.id {
            return Err(ManifestError::SelfDependency);
        }
        if !dependency_ids.insert(dependency.id.clone()) {
            return Err(ManifestError::DuplicateDependency(dependency.id.clone()));
        }
    }
    let mut conflict_ids = BTreeSet::new();
    for conflict in &manifest.conflicts {
        if conflict.id == manifest.id {
            return Err(ManifestError::SelfConflict);
        }
        if !conflict_ids.insert(conflict.id.clone()) {
            return Err(ManifestError::DuplicateConflict(conflict.id.clone()));
        }
    }

    let mut variant_ids = BTreeSet::new();
    let mut content = BTreeMap::<VirtualPath, ContentExpectation>::new();
    for variant in &manifest.variants {
        validate_variant_id(&variant.id)?;
        if !variant_ids.insert(variant.id.clone()) {
            return Err(ManifestError::DuplicateVariant(variant.id.clone()));
        }
        if variant.games.is_empty() {
            return Err(ManifestError::VariantWithoutGame(variant.id.clone()));
        }
        if variant.operations.is_empty() && variant.optional_groups.is_empty() {
            return Err(ManifestError::VariantWithoutOperations(variant.id.clone()));
        }

        let mut group_ids = BTreeSet::new();
        for group in &variant.optional_groups {
            if manifest.format_version < 3 {
                return Err(ManifestError::OptionalGroupsRequireVersion3);
            }
            validate_variant_id(&group.id)
                .map_err(|_| ManifestError::InvalidOptionalGroupId(group.id.clone()))?;
            validate_display_text("optional group name", &group.name, 256)?;
            if !group_ids.insert(group.id.clone()) {
                return Err(ManifestError::DuplicateOptionalGroup {
                    variant: variant.id.clone(),
                    group: group.id.clone(),
                });
            }
            if group.operations.is_empty() {
                return Err(ManifestError::EmptyOptionalGroup {
                    variant: variant.id.clone(),
                    group: group.id.clone(),
                });
            }
        }

        let mut targets = BTreeSet::new();
        for operation in variant.operations.iter().chain(
            variant
                .optional_groups
                .iter()
                .flat_map(|group| group.operations.iter()),
        ) {
            if matches!(
                operation,
                OperationSpec::Transform { .. }
                    | OperationSpec::ListPatch { .. }
                    | OperationSpec::ListPatchSet { .. }
            ) && manifest.format_version < 2
            {
                return Err(ManifestError::RecipeRequiresVersion2);
            }
            if manifest.format_version < 4
                && (matches!(operation, OperationSpec::CopyOriginal { .. })
                    || matches!(operation, OperationSpec::Transform { recipe, .. } if recipe_contains_original_copy(recipe)))
            {
                return Err(ManifestError::OriginalCopyRequiresVersion4);
            }
            let target = operation.target();
            if matches!(&target, AssetTarget::PartitionedPath { .. }) && manifest.format_version < 2
            {
                return Err(ManifestError::PartitionRequiresVersion2);
            }
            if !targets.insert(target.clone()) {
                return Err(ManifestError::DuplicateTarget {
                    variant: variant.id.clone(),
                    target,
                });
            }
            if let OperationSpec::Transform { recipe, .. } = operation {
                validate_recipe(recipe, 1, &mut 0)?;
            }
            if let OperationSpec::ListPatchSet { sources, .. } = operation
                && sources.is_empty()
            {
                return Err(ManifestError::EmptyListPatchSet);
            }
            for (source, size, digest) in operation.content() {
                if !source.as_str().starts_with("content/") {
                    return Err(ManifestError::ContentOutsideRoot(source.clone()));
                }
                if size > limits.max_entry_bytes {
                    return Err(ManifestError::ContentTooLarge {
                        path: source.clone(),
                        actual: size,
                        maximum: limits.max_entry_bytes,
                    });
                }
                let expectation = ContentExpectation { size, digest };
                if let Some(previous) = content.insert(source.clone(), expectation)
                    && previous != expectation
                {
                    return Err(ManifestError::InconsistentContent(source.clone()));
                }
            }
        }
    }
    Ok(content)
}

fn validate_recipe(
    recipe: &ArchiveRecipeSpec,
    depth: usize,
    entry_count: &mut usize,
) -> Result<(), ManifestError> {
    const MAX_RECIPE_DEPTH: usize = 16;
    const MAX_RECIPE_ENTRIES: usize = 65_536;
    if depth > MAX_RECIPE_DEPTH {
        return Err(ManifestError::RecipeTooDeep);
    }
    if recipe.entries.is_empty() {
        return Err(ManifestError::EmptyRecipe);
    }
    let mut selectors = BTreeSet::new();
    for entry in &recipe.entries {
        *entry_count = entry_count
            .checked_add(1)
            .ok_or(ManifestError::RecipeTooLarge)?;
        if *entry_count > MAX_RECIPE_ENTRIES {
            return Err(ManifestError::RecipeTooLarge);
        }
        if !selectors.insert(entry.selector.clone()) {
            return Err(ManifestError::DuplicateRecipeSelector);
        }
        if let ArchiveSelectorSpec::Named { name, .. } = &entry.selector
            && (name.is_empty()
                || name.len() > 4
                || !name.bytes().all(|byte| byte.is_ascii_graphic()))
        {
            return Err(ManifestError::InvalidRecipeName(name.clone()));
        }
        if recipe.format == ArchiveFormatSpec::Imgz
            && (!matches!(&entry.selector, ArchiveSelectorSpec::Position { .. })
                || !matches!(&entry.action, ArchiveEntryActionSpec::Replace { .. }))
        {
            return Err(ManifestError::InvalidImgzRecipe);
        }
        if matches!(
            recipe.format,
            ArchiveFormatSpec::BarV1 | ArchiveFormatSpec::BarV1Player | ArchiveFormatSpec::BarV1Raw
        ) && matches!(&entry.selector, ArchiveSelectorSpec::Name { .. })
        {
            return Err(ManifestError::InvalidBarRecipe);
        }
        if recipe.format == ArchiveFormatSpec::BbsArc {
            let valid_selector = matches!(
                &entry.selector,
                ArchiveSelectorSpec::Name { name }
                    if moogle_formats_bbs_arc::valid_name(name)
            );
            let valid_action = match &entry.action {
                ArchiveEntryActionSpec::Replace { .. } => true,
                ArchiveEntryActionSpec::Transform { recipe } => {
                    recipe.format == ArchiveFormatSpec::BbsArc
                }
                _ => false,
            };
            if !valid_selector || !valid_action {
                return Err(ManifestError::InvalidBbsArcRecipe);
            }
        }
        if let ArchiveEntryActionSpec::Transform { recipe } = &entry.action {
            validate_recipe(recipe, depth + 1, entry_count)?;
        }
        if let ArchiveEntryActionSpec::AreaDataScript { sources } = &entry.action
            && sources.is_empty()
        {
            return Err(ManifestError::EmptyAreaDataScript);
        }
        if let ArchiveEntryActionSpec::SynthesisPatch { sources, .. } = &entry.action
            && sources.is_empty()
        {
            return Err(ManifestError::EmptySynthesisPatch);
        }
    }
    Ok(())
}

fn recipe_contains_original_copy(recipe: &ArchiveRecipeSpec) -> bool {
    recipe.entries.iter().any(|entry| match &entry.action {
        ArchiveEntryActionSpec::CopyOriginal { .. } => true,
        ArchiveEntryActionSpec::Transform { recipe } => recipe_contains_original_copy(recipe),
        _ => false,
    })
}

fn validate_display_text(
    field: &'static str,
    value: &str,
    maximum: usize,
) -> Result<(), ManifestError> {
    if value.trim().is_empty() {
        return Err(ManifestError::EmptyText(field));
    }
    if value.len() > maximum {
        return Err(ManifestError::TextTooLong { field, maximum });
    }
    Ok(())
}

fn validate_variant_id(value: &str) -> Result<(), ManifestError> {
    if value.is_empty()
        || value.len() > 128
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
    {
        return Err(ManifestError::InvalidVariantId(value.to_owned()));
    }
    Ok(())
}
