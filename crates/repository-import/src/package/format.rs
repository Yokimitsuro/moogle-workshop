//! The contents of `khmod.toml`, as they are written.
//!
//! Keep the order of the fields: the digest of a package depends on it.

use serde::Serialize;

#[derive(Debug, Serialize)]
pub(super) struct PackageManifest {
    pub format_version: u32,
    pub id: String,
    pub name: String,
    pub version: String,
    pub authors: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub dependencies: Vec<PackageDependency>,
    pub variants: Vec<PackageVariant>,
}

#[derive(Debug, Serialize)]
pub(crate) struct PackageDependency {
    pub id: String,
    pub requirement: &'static str,
    pub optional: bool,
}

#[derive(Debug, Serialize)]
pub(super) struct PackageVariant {
    pub id: String,
    pub games: Vec<String>,
    pub editions: Vec<String>,
    pub operations: Vec<PackageOperation>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub optional_groups: Vec<PackageOptionalGroup>,
}

#[derive(Debug, Serialize)]
pub(super) struct PackageOptionalGroup {
    pub id: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub only_one_of: Option<String>,
    pub operations: Vec<PackageOperation>,
}

#[derive(Debug, Serialize)]
pub(super) struct PackageOperation {
    pub target: PackageTarget,
    #[serde(flatten)]
    pub action: PackageAction,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub if_target_exists: bool,
}

/// A change to a whole file.
#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(super) enum PackageAction {
    Add(PackageContent),
    Replace(PackageContent),
    CopyOriginal {
        source: PackageTarget,
    },
    ListPatchSet {
        table: &'static str,
        sources: Vec<PackageContent>,
    },
    Transform {
        recipe: PackageRecipe,
    },
}

/// The changes to the entries of an archive.
#[derive(Debug, Serialize)]
pub(super) struct PackageRecipe {
    pub format: &'static str,
    pub entries: Vec<PackageEntry>,
}

#[derive(Debug, Serialize)]
pub(super) struct PackageEntry {
    pub selector: PackageSelector,
    pub action: PackageEntryAction,
}

#[derive(Debug, Serialize)]
#[serde(tag = "by", rename_all = "snake_case")]
pub(super) enum PackageSelector {
    Position { position: u32 },
    Named { kind: u16, name: String },
    Name { name: String },
}

#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(super) enum PackageEntryAction {
    Replace(PackageContent),
    CopyOriginal {
        source: PackageTarget,
    },
    ListPatch {
        table: &'static str,
        #[serde(flatten)]
        content: PackageContent,
        /// More files, in the order they are applied.
        #[serde(skip_serializing_if = "Vec::is_empty")]
        then: Vec<PackageContent>,
    },
    MessagePatch {
        format: &'static str,
        language: &'static str,
        #[serde(flatten)]
        content: PackageContent,
        #[serde(skip_serializing_if = "Vec::is_empty")]
        then: Vec<PackageContent>,
    },
    SpawnPoint(PackageContent),
    AreaDataScript {
        sources: Vec<PackageContent>,
    },
    SynthesisPatch {
        format: &'static str,
        sources: Vec<PackageContent>,
    },
    Transform {
        recipe: Box<PackageRecipe>,
    },
}

/// A file of the package.
#[derive(Debug, Serialize)]
pub(super) struct PackageContent {
    pub source: String,
    pub size: u64,
    pub sha256: String,
}

/// A file of the game.
#[derive(Debug, Serialize)]
pub(super) struct PackageTarget {
    pub path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub partition: Option<String>,
}
