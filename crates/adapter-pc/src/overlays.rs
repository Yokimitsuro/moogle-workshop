//! Chooses which changes are served by Panacea instead of rebuilding packages.

use moogle_adapter_api::Observer;
use moogle_domain::{
    ArchiveRecipe, AssetTarget, ContentRef, ListPatchKind, PatchAction, PatchOperation, PatchPlan,
};
use std::collections::BTreeMap;

use crate::adapter::PcAdapter;
use crate::archive::{
    archive_recipe_can_create, validate_archive_recipe, validate_root_list_patch,
};
use crate::error::{Error, Result};
use crate::languages::other_versions;
use crate::lua_backend::{self, Overlay, OverlayContent};
use crate::progress::check;
use crate::routes::{RouteTarget, merge_archive_recipes, split_remastered};

/// The operations that still change the packages.
#[derive(Default)]
struct NativeOperations {
    operations: Vec<PatchOperation>,
    optional: Vec<usize>,
}

impl NativeOperations {
    fn push(&mut self, operation: &PatchOperation, optional: bool) {
        if optional {
            self.optional.push(self.operations.len());
        }
        self.operations.push(operation.clone());
    }
}

impl PcAdapter {
    /// Splits a plan into changes for the packages and files for Panacea.
    ///
    /// New files always go to Panacea. Existing ones only when a preference allows
    /// it, because the profile already needs Panacea. Optional changes to files
    /// that do not exist are dropped, and so are recipes for a language that this
    /// release does not have. What Panacea cannot serve stays in the plan,
    /// where the strict checks accept or reject it before anything is written.
    pub fn partition_panacea_overlays(
        &self,
        plan: &PatchPlan,
        prefer_direct_overlays: bool,
        prefer_structured_overlays: bool,
        observer: &mut Observer<'_>,
    ) -> Result<(PatchPlan, Vec<Overlay>)> {
        if plan.installation() != self.id {
            return Err(Error::Invalid("plan belongs to a different installation"));
        }
        let mut native = NativeOperations::default();
        let mut overlays = BTreeMap::<String, (usize, Overlay)>::new();
        let mut bundles = BTreeMap::new();
        let partitioned = partitioned_files(plan);
        for (index, operation) in plan.operations().iter().enumerate() {
            check(
                observer,
                "resolving-panacea-overlays",
                index as u64,
                plan.operations().len() as u64,
            )?;
            let optional = plan.target_is_optional(index);
            let Some(path) =
                self.panacea_path(operation, optional, prefer_direct_overlays, &partitioned)
            else {
                native.push(operation, optional);
                continue;
            };
            let direct = is_direct(&operation.action);
            let exists = self.direct_target_exists(path, &mut bundles)?;
            let structured = matches!(
                &operation.action,
                PatchAction::CopyOriginal(_)
                    | PatchAction::ListPatch { .. }
                    | PatchAction::Transform(_)
            );
            if exists
                && !((prefer_direct_overlays && direct)
                    || (prefer_structured_overlays && structured))
            {
                native.push(operation, optional);
                continue;
            }
            // Changes to a file that this release only has in other languages do nothing.
            if !exists && (optional || (!direct && self.has_other_version(path))) {
                continue;
            }
            let key = path.to_ascii_lowercase();
            let lower = overlays.get(&key).map(|(_, overlay)| &overlay.content);
            let over_original = exists && prefer_structured_overlays;
            let overlay = match &operation.action {
                // A copy needs packages without changes.
                PatchAction::CopyOriginal(source) if prefer_structured_overlays => {
                    if let AssetTarget::Path(source) = source
                        && self.has_other_version(source.as_str())
                    {
                        continue;
                    }
                    self.resolve_original_target(source)?;
                    let source = source.clone();
                    Some(lua_backend::original_overlay(self.game, path, source)?)
                }
                _ => self.make_overlay(path, operation, lower, over_original)?,
            };
            match overlay {
                Some(overlay) => {
                    overlays.insert(key, (index, overlay));
                }
                None => native.push(operation, false),
            }
        }
        let mut overlays = overlays.into_values().collect::<Vec<_>>();
        overlays.sort_by_key(|(order, _)| *order);
        Ok((
            PatchPlan::new_with_optional_targets(
                plan.installation(),
                native.operations,
                native.optional,
            )
            .map_err(|_| Error::Invalid("asset plan size"))?,
            overlays.into_iter().map(|(_, overlay)| overlay).collect(),
        ))
    }

    /// Whether the game does not have this file, but has it in another language.
    fn has_other_version(&self, path: &str) -> bool {
        let base = split_remastered(path).map_or(path, |(base, _)| base);
        let has_file = |path: &str| self.has_file(path);
        !has_file(base) && other_versions(base).iter().any(|path| has_file(path))
    }

    fn has_file(&self, path: &str) -> bool {
        let mut packages = self.pairs.iter().filter(|pair| pair.implicit);
        packages.any(|pair| pair.index.find(path).is_some())
    }

    /// The path that Panacea would use. It does not know about packages, so a file for only one
    /// of them needs a name that nobody else uses.
    fn panacea_path<'a>(
        &self,
        operation: &'a PatchOperation,
        optional: bool,
        prefer_direct_overlays: bool,
        partitioned: &BTreeMap<String, Option<ContentRef>>,
    ) -> Option<&'a str> {
        match &operation.target {
            AssetTarget::Path(path) => Some(path.as_str()),
            AssetTarget::PartitionedPath { partition, path } => {
                let is_unique = partitioned
                    .get(&path.as_str().to_ascii_lowercase())
                    .is_some_and(Option::is_some);
                let is_known = self
                    .pairs
                    .iter()
                    .any(|pair| pair.matches_partition(partition.as_str()));
                let can_serve = prefer_direct_overlays
                    && !optional
                    && is_direct(&operation.action)
                    && is_unique
                    && is_known;
                can_serve.then_some(path.as_str())
            }
            AssetTarget::Opaque { .. } => None,
        }
    }

    /// The file for Panacea, or `None` when it cannot be made. `lower` is the file of the mods
    /// with less priority.
    fn make_overlay(
        &self,
        path: &str,
        operation: &PatchOperation,
        lower: Option<&OverlayContent>,
        over_original: bool,
    ) -> Result<Option<Overlay>> {
        Ok(match &operation.action {
            PatchAction::Replace(content) | PatchAction::Add(content) => {
                Some(lua_backend::overlay(self.game, path, content.clone())?)
            }
            PatchAction::ListPatch { kind, patches } if over_original => {
                Some(self.list_overlay(path, &operation.target, *kind, patches, lower)?)
            }
            PatchAction::Transform(recipe)
                if !path.to_ascii_lowercase().starts_with("remastered/") =>
            {
                self.archive_overlay(path, &operation.target, recipe, lower, over_original)?
            }
            _ => None,
        })
    }

    /// A data table of the game with `patches` applied after the ones in `lower`.
    fn list_overlay(
        &self,
        path: &str,
        source: &AssetTarget,
        kind: ListPatchKind,
        patches: &[ContentRef],
        lower: Option<&OverlayContent>,
    ) -> Result<Overlay> {
        let target = split_remastered(path).map_or(RouteTarget::Base, |(_, section)| {
            RouteTarget::Section(section.to_owned())
        });
        validate_root_list_patch(self.game, path, &target, &kind, patches)?;
        let mut merged = match lower {
            Some(OverlayContent::OriginalListPatch {
                kind: lower_kind,
                patches,
                ..
            }) if *lower_kind == kind => patches.clone(),
            _ => Vec::new(),
        };
        merged.extend(patches.iter().cloned());
        lua_backend::original_list_patch_overlay(self.game, path, source.clone(), kind, merged)
    }

    /// An archive with `recipe` applied over `lower`, over the file of the game or
    /// over nothing. `None` when the recipe needs a file that is not available.
    fn archive_overlay(
        &self,
        path: &str,
        target: &AssetTarget,
        recipe: &ArchiveRecipe,
        lower: Option<&OverlayContent>,
        over_original: bool,
    ) -> Result<Option<Overlay>> {
        validate_archive_recipe(recipe, path, self.game)?;
        let merge = |lower: &ArchiveRecipe| -> Result<ArchiveRecipe> {
            let mut merged = lower.clone();
            merge_archive_recipes(&mut merged, recipe);
            validate_archive_recipe(&merged, path, self.game)?;
            Ok(merged)
        };
        let from_mod = |base: Option<&ContentRef>, recipe| {
            lua_backend::archive_overlay(self.game, path, base.cloned(), recipe).map(Some)
        };
        let from_game = |source: &AssetTarget, recipe| {
            lua_backend::original_archive_overlay(self.game, path, source.clone(), recipe).map(Some)
        };
        match lower {
            Some(OverlayContent::Direct(base)) => from_mod(Some(base), recipe.clone()),
            Some(OverlayContent::Archive {
                base,
                recipe: lower,
            }) => {
                let merged = merge(lower)?;
                if base.is_some() || archive_recipe_can_create(&merged) {
                    from_mod(base.as_ref(), merged)
                } else {
                    Ok(None)
                }
            }
            Some(OverlayContent::OriginalArchive {
                source,
                recipe: lower,
            }) => from_game(source, merge(lower)?),
            Some(OverlayContent::Original(_) | OverlayContent::OriginalListPatch { .. }) => {
                from_game(target, recipe.clone())
            }
            None if over_original => from_game(target, recipe.clone()),
            None if archive_recipe_can_create(recipe) => from_mod(None, recipe.clone()),
            None => Ok(None),
        }
    }
}

/// Whether the mod has the whole file.
fn is_direct(action: &PatchAction) -> bool {
    matches!(action, PatchAction::Replace(_) | PatchAction::Add(_))
}

/// Files that the plan writes to a named package. The value is `None` when
/// different packages receive different files under the same name.
fn partitioned_files(plan: &PatchPlan) -> BTreeMap<String, Option<ContentRef>> {
    let mut files = BTreeMap::<String, Option<ContentRef>>::new();
    for operation in plan.operations() {
        let AssetTarget::PartitionedPath { path, .. } = &operation.target else {
            continue;
        };
        let (PatchAction::Replace(content) | PatchAction::Add(content)) = &operation.action else {
            continue;
        };
        files
            .entry(path.as_str().to_ascii_lowercase())
            .and_modify(|selected| {
                if selected.as_ref() != Some(content) {
                    *selected = None;
                }
            })
            .or_insert_with(|| Some(content.clone()));
    }
    files
}
