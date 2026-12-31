//! What a recipe does, once it has been checked.

use super::convert::AssetOption;
use super::motionset::LegacyMotionsetType;
use super::tables::{NativeListPatchKind, NativeMessageLanguage, NativeSynthesisPatchKind};

#[derive(Debug, Clone)]
pub(crate) struct NativeAsset {
    pub target: String,
    pub package: Option<String>,
    pub action: NativeAction,
    pub target_is_optional: bool,
    /// The option that turns this change on.
    pub optional: Option<AssetOption>,
}

/// What a recipe does with a file of the game. Texts are paths in the repository.
#[derive(Debug, Clone)]
pub(crate) enum NativeAction {
    Copy(String),
    /// A PAK file, for the games that load the ones of the mods.
    AddPak(String),
    CopyOriginal(String),
    /// An archive of the mod, with other files of the mod inside.
    ChangedCopy {
        source: String,
        changes: ArchiveTree,
    },
    BdScript(String),
    Imgd(NativeImageSource),
    Fac(Vec<NativeImageSource>),
    Imgz(Vec<NativeIndexedImageSource>),
    Archive(ArchiveTree),
    BbsArc(ArchiveTree),
    ListPatch {
        kind: NativeListPatchKind,
        sources: Vec<String>,
    },
    RootListPatch {
        kind: NativeListPatchKind,
        sources: Vec<String>,
    },
    MessagePatch {
        language: NativeMessageLanguage,
        sources: Vec<String>,
    },
    SpawnPoint {
        source: String,
    },
    AreaDataScript {
        sources: Vec<String>,
    },
    SynthesisPatch {
        kind: NativeSynthesisPatchKind,
        sources: Vec<String>,
    },
    Kh1ArdResource {
        sources: Vec<String>,
    },
}

#[derive(Debug, Clone)]
pub(crate) struct NativeImageSource {
    pub path: String,
    pub swizzled: bool,
}

#[derive(Debug, Clone)]
pub(crate) struct NativeIndexedImageSource {
    pub index: u32,
    pub image: NativeImageSource,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum NativeSelector {
    Position(u32),
    Named { kind: u16, name: String },
    Name(String),
}

#[derive(Debug, Clone)]
pub(crate) struct ArchiveTree {
    pub motionset_type: Option<LegacyMotionsetType>,
    pub entries: Vec<ArchiveTreeEntry>,
}

#[derive(Debug, Clone)]
pub(crate) struct ArchiveTreeEntry {
    pub selector: NativeSelector,
    pub action: NativeAction,
}
