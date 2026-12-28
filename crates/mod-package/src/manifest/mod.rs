//! The `khmod.toml` of a package.

mod content;
mod operation;
mod recipe;
mod schema;
mod tables;
mod target;
mod validate;

pub(crate) use content::ContentExpectation;
pub use operation::OperationSpec;
pub use recipe::{
    ArchiveEntryActionSpec, ArchiveEntryRecipeSpec, ArchiveRecipeSpec, ArchiveSelectorSpec,
};
pub use schema::{
    ConflictSpec, DependencySpec, ModManifest, OptionalOperationGroup, VariantManifest,
};
pub use tables::{ListPatchKindSpec, MessageLanguageSpec, MessagePatchFormatSpec};
pub use target::{OpaqueTarget, PathTarget, TargetSpec};
pub(crate) use validate::validate_manifest;
