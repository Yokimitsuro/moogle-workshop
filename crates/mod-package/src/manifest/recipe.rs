//! The changes to the entries of an archive.

use moogle_domain::{
    ArchiveEntryAction, ArchiveEntryRecipe, ArchiveEntrySelector, ArchiveFormat, ArchiveRecipe,
    Digest, ModId, VirtualPath,
};
use serde::Deserialize;

use super::content::{Content, contents_of};
use super::tables::{
    ListPatchKindSpec, MessageLanguageSpec, MessagePatchFormatSpec, SynthesisPatchFormatSpec,
};
use super::target::TargetSpec;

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
        /// More patches, in the order they are applied.
        #[serde(default)]
        then: Vec<ArchiveContentSpec>,
    },
    /// Patch a selected message list using one verified declarative source.
    MessagePatch {
        format: MessagePatchFormatSpec,
        language: MessageLanguageSpec,
        source: VirtualPath,
        size: u64,
        sha256: Digest,
        /// More patches, in the order they are applied.
        #[serde(default)]
        then: Vec<ArchiveContentSpec>,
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
    pub(super) fn to_domain(&self, package: &ModId) -> ArchiveRecipe {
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

    /// The files of the package that the recipe uses, also in nested archives.
    pub(super) fn content(&self) -> Vec<Content<'_>> {
        self.entries
            .iter()
            .flat_map(|entry| entry.action.content())
            .collect()
    }
}

impl ArchiveContentSpec {
    pub(super) fn content(&self) -> Content<'_> {
        Content(&self.source, self.size, self.sha256)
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
    fn content(&self) -> Vec<Content<'_>> {
        match self {
            Self::Replace {
                source,
                size,
                sha256,
            }
            | Self::SpawnPoint {
                source,
                size,
                sha256,
            } => vec![Content(source, *size, *sha256)],
            Self::ListPatch {
                source,
                size,
                sha256,
                then,
                ..
            }
            | Self::MessagePatch {
                source,
                size,
                sha256,
                then,
                ..
            } => std::iter::once(Content(source, *size, *sha256))
                .chain(then.iter().map(ArchiveContentSpec::content))
                .collect(),
            Self::CopyOriginal { .. } => Vec::new(),
            Self::AreaDataScript { sources } | Self::SynthesisPatch { sources, .. } => {
                sources.iter().map(ArchiveContentSpec::content).collect()
            }
            Self::Transform { recipe } => recipe.content(),
        }
    }

    fn to_domain(&self, package: &ModId) -> ArchiveEntryAction {
        let patches = || contents_of(&self.content(), package);
        match self {
            Self::Replace {
                source,
                size,
                sha256,
            } => ArchiveEntryAction::Replace(Content(source, *size, *sha256).of(package)),
            Self::CopyOriginal { source } => ArchiveEntryAction::CopyOriginal(source.to_domain()),
            Self::ListPatch { table, .. } => ArchiveEntryAction::ListPatch {
                kind: (*table).into(),
                patches: patches(),
            },
            Self::MessagePatch {
                format, language, ..
            } => ArchiveEntryAction::MessagePatch {
                kind: format.to_domain(*language),
                patches: patches(),
            },
            Self::SpawnPoint {
                source,
                size,
                sha256,
            } => ArchiveEntryAction::SpawnPoint {
                source: Content(source, *size, *sha256).of(package),
            },
            Self::AreaDataScript { .. } => {
                ArchiveEntryAction::AreaDataScript { sources: patches() }
            }
            Self::SynthesisPatch { format, .. } => ArchiveEntryAction::ListPatch {
                kind: (*format).into(),
                patches: patches(),
            },
            Self::Transform { recipe } => {
                ArchiveEntryAction::Transform(Box::new(recipe.to_domain(package)))
            }
        }
    }
}
