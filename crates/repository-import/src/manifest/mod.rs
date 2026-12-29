//! The `mod.yml` of a repository and what it asks for.

mod actions;
mod checks;
mod convert;
mod motionset;
mod parse;
mod schema;
mod tables;
#[cfg(test)]
mod tests;

pub(crate) use actions::{
    ArchiveTree, NativeAction, NativeAsset, NativeImageSource, NativeSelector,
};
pub(crate) use motionset::LegacyMotionsetType;
#[cfg(test)]
pub(crate) use parse::parse;
pub(crate) use parse::{check_yaml, read_manifest};
pub(crate) use schema::{Asset, LegacyDependency, LegacyManifest};
