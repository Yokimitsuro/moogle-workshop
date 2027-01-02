//! Finds where each change of a plan goes inside the game packages.

use moogle_adapter_api::Observer;
use moogle_domain::{
    ArchiveEntryAction, ArchiveFormat, ArchiveRecipe, AssetPartition, AssetTarget, ContentRef,
    ListPatchKind, PatchAction, PatchPlan, VirtualPath,
};
use moogle_formats_pc_package::{Bundle, MAX_PAYLOAD};
use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};

use crate::adapter::PcAdapter;
use crate::archive::{is_bar_format, validate_archive_recipe, validate_root_list_patch};
use crate::error::{Error, Result};
use crate::lua_backend::PluginFile;
use crate::pair::bundles_for_route;
use crate::progress::check;

pub(crate) struct Route {
    pub(super) pair: usize,
    pub(super) bundle: usize,
    pub(super) target: RouteTarget,
    pub(super) action: RouteAction,
}

#[derive(Clone)]
pub(crate) enum RouteAction {
    Replace(ContentRef),
    CopyOriginal(AssetTarget),
    ListPatch {
        kind: ListPatchKind,
        patches: Vec<ContentRef>,
    },
    Transform(ArchiveRecipe),
}

impl RouteAction {
    /// `None` when these packages do not support the action.
    fn from_patch(action: &PatchAction) -> Option<Self> {
        Some(match action {
            PatchAction::Replace(content) => Self::Replace(content.clone()),
            PatchAction::CopyOriginal(source) => Self::CopyOriginal(source.clone()),
            PatchAction::ListPatch { kind, patches } => Self::ListPatch {
                kind: *kind,
                patches: patches.clone(),
            },
            PatchAction::Transform(recipe) => Self::Transform(recipe.clone()),
            _ => return None,
        })
    }

    /// Adds a change with higher priority. Returns `false` when the two cannot
    /// be combined and the new one must replace this one.
    fn merge(&mut self, higher: &Self) -> bool {
        match (self, higher) {
            (Self::Transform(lower), Self::Transform(higher)) => {
                merge_archive_recipes(lower, higher);
                true
            }
            (
                Self::ListPatch {
                    kind: lower_kind,
                    patches: lower,
                },
                Self::ListPatch {
                    kind: higher_kind,
                    patches: higher,
                },
            ) if lower_kind == higher_kind => {
                lower.extend(higher.iter().cloned());
                true
            }
            _ => false,
        }
    }
}

/// Adds the changes of `higher` to `lower`. When both change the same entry in
/// ways that cannot be combined, `higher` wins.
pub(crate) fn merge_archive_recipes(lower: &mut ArchiveRecipe, higher: &ArchiveRecipe) {
    if lower.format != higher.format {
        if is_bar_format(lower.format) && is_bar_format(higher.format) {
            if lower.format == ArchiveFormat::BarV1 {
                lower.format = higher.format;
            }
        } else {
            *lower = higher.clone();
            return;
        }
    }
    for higher_entry in &higher.entries {
        if let Some(lower_entry) = lower
            .entries
            .iter_mut()
            .find(|entry| entry.selector == higher_entry.selector)
        {
            match (&mut lower_entry.action, &higher_entry.action) {
                (
                    ArchiveEntryAction::ListPatch {
                        kind: lower_kind,
                        patches: lower_patches,
                    },
                    ArchiveEntryAction::ListPatch {
                        kind: higher_kind,
                        patches: higher_patches,
                    },
                ) if lower_kind == higher_kind => {
                    lower_patches.extend(higher_patches.iter().cloned());
                }
                (
                    ArchiveEntryAction::MessagePatch {
                        kind: lower_kind,
                        patches: lower_patches,
                    },
                    ArchiveEntryAction::MessagePatch {
                        kind: higher_kind,
                        patches: higher_patches,
                    },
                ) if lower_kind == higher_kind => {
                    lower_patches.extend(higher_patches.iter().cloned());
                }
                (
                    ArchiveEntryAction::AreaDataScript {
                        sources: lower_sources,
                    },
                    ArchiveEntryAction::AreaDataScript {
                        sources: higher_sources,
                    },
                ) => {
                    lower_sources.extend(higher_sources.iter().cloned());
                }
                (
                    ArchiveEntryAction::Transform(lower_nested),
                    ArchiveEntryAction::Transform(higher_nested),
                ) => merge_archive_recipes(lower_nested, higher_nested),
                _ => *lower_entry = higher_entry.clone(),
            }
        } else {
            lower.entries.push(higher_entry.clone());
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum RouteTarget {
    Base,
    Section(String),
}

/// The original file and the name of one of its HD parts. The name can have folders:
/// `remastered/limit/us/jack.bar/se/limit/se407`.
pub(crate) fn split_remastered(path: &str) -> Option<(&str, &str)> {
    let rest = path.strip_prefix("remastered/")?;
    let mut start = 0;
    for (slash, _) in rest.match_indices('/') {
        if rest[start..slash].contains('.') {
            return Some((&rest[..slash], &rest[slash + 1..]));
        }
        start = slash + 1;
    }
    rest.rsplit_once('/')
}

impl RouteTarget {
    /// Splits a mod path into the base asset and the part of it that changes.
    fn split(path: &str) -> Option<(&str, Self)> {
        let (base, target) = match split_remastered(path) {
            Some((_, "")) => return None,
            Some((base, section)) => (base, Self::Section(section.to_owned())),
            None if is_runtime_file(path) => return None,
            None => (path, Self::Base),
        };
        (!base.is_empty() && base.is_ascii()).then_some((base, target))
    }
}

/// Scripts, plugins and loader files never go inside the game packages.
fn is_runtime_file(path: &str) -> bool {
    path.starts_with("scripts/")
        || path.starts_with("dll/")
        || path.eq_ignore_ascii_case("DBGHELP.dll")
        || path.eq_ignore_ascii_case("LuaBackend.toml")
}

/// Every original asset that the plan copies.
fn original_sources(plan: &PatchPlan) -> BTreeSet<&AssetTarget> {
    fn collect<'a>(recipe: &'a ArchiveRecipe, output: &mut BTreeSet<&'a AssetTarget>) {
        for entry in &recipe.entries {
            match &entry.action {
                ArchiveEntryAction::CopyOriginal(source) => {
                    output.insert(source);
                }
                ArchiveEntryAction::Transform(recipe) => collect(recipe, output),
                _ => {}
            }
        }
    }
    let mut sources = BTreeSet::new();
    for operation in plan.operations() {
        match &operation.action {
            PatchAction::CopyOriginal(source) => {
                sources.insert(source);
            }
            PatchAction::Transform(recipe) => collect(recipe, &mut sources),
            _ => {}
        }
    }
    sources
}

impl PcAdapter {
    /// Finds the package entry of every operation and combines the changes to the
    /// same one. The plan goes from the lowest to the highest priority.
    pub(super) fn routes(
        &self,
        plan: &PatchPlan,
        observer: &mut Observer<'_>,
    ) -> Result<Vec<Route>> {
        if plan.installation() != self.id {
            return Err(Error::Invalid("plan belongs to a different installation"));
        }
        if plan.operations().len() > 50_000 {
            return Err(Error::Invalid("operation count"));
        }
        for source in original_sources(plan) {
            self.resolve_original_target(source)?;
        }
        let mut routes: BTreeMap<(usize, usize, RouteTarget), Route> = BTreeMap::new();
        let mut bundles = BTreeMap::new();
        let mut section_count = 0usize;
        for (i, operation) in plan.operations().iter().enumerate() {
            check(
                observer,
                "resolving-targets",
                i as u64,
                plan.operations().len() as u64,
            )?;
            let (path, partition) = match &operation.target {
                AssetTarget::Path(path) => (path, None),
                AssetTarget::PartitionedPath { partition, path } => (path, Some(partition)),
                AssetTarget::Opaque { .. } => {
                    return Err(Error::Unsupported("opaque target".into()));
                }
            };
            let raw = path.as_str();
            let unsupported = || Error::Unsupported(path.to_string());
            let action = RouteAction::from_patch(&operation.action).ok_or_else(unsupported)?;
            let (base, target) = RouteTarget::split(raw).ok_or_else(unsupported)?;
            self.check_action(path, base, &target, &action)?;
            let Some((pair, bundle)) = self.find_bundle(path, base, partition)? else {
                if plan.target_is_optional(i) {
                    continue;
                }
                return Err(Error::Missing(path.to_string()));
            };
            if let Entry::Vacant(entry) = bundles.entry((pair, bundle)) {
                let data = bundles_for_route(&self.root, &self.pairs[pair], bundle)?;
                section_count += data.sections.len();
                if section_count > 200_000 {
                    return Err(Error::Invalid("bundle metadata limit"));
                }
                entry.insert(data);
            }
            if let RouteTarget::Section(name) = &target
                && !bundles[&(pair, bundle)]
                    .sections
                    .iter()
                    .any(|section| section.name == *name)
            {
                if plan.target_is_optional(i) {
                    continue;
                }
                return Err(Error::Missing(path.to_string()));
            }
            let key = (pair, bundle, target.clone());
            if let Some(existing) = routes.get_mut(&key)
                && existing.action.merge(&action)
            {
                if let RouteAction::Transform(recipe) = &existing.action {
                    validate_archive_recipe(recipe, raw, self.game)?;
                }
                continue;
            }
            routes.insert(
                key,
                Route {
                    pair,
                    bundle,
                    target,
                    action,
                },
            );
        }
        Ok(routes.into_values().collect())
    }

    fn check_action(
        &self,
        path: &VirtualPath,
        base: &str,
        target: &RouteTarget,
        action: &RouteAction,
    ) -> Result<()> {
        match action {
            RouteAction::Replace(content) if content.size > MAX_PAYLOAD => {
                Err(Error::Unsupported(path.to_string()))
            }
            RouteAction::Transform(recipe) => validate_archive_recipe(recipe, base, self.game),
            RouteAction::ListPatch { kind, patches } => {
                validate_root_list_patch(self.game, path.as_str(), target, kind, patches)
            }
            RouteAction::Replace(_) | RouteAction::CopyOriginal(_) => Ok(()),
        }
    }

    /// The package and the entry with this file. Two packages with the same file are an error.
    fn find_bundle(
        &self,
        path: &VirtualPath,
        base: &str,
        partition: Option<&AssetPartition>,
    ) -> Result<Option<(usize, usize)>> {
        let partition = partition.map(|partition| partition.as_str());
        if let Some(name) = partition
            && !self.pairs.iter().any(|pair| pair.matches_partition(name))
        {
            return Err(Error::Unsupported(format!(
                "storage partition {name} for {}",
                self.game
            )));
        }
        let mut found = self
            .pairs
            .iter()
            .enumerate()
            .filter(|(_, pair)| pair.selected(partition))
            .filter_map(|(index, pair)| Some((index, pair.index.find(base)?)));
        let first = found.next();
        if found.next().is_some() {
            return Err(Error::Missing(path.to_string()));
        }
        Ok(first)
    }

    /// Whether the game already has the file that `raw` names.
    pub(super) fn direct_target_exists(
        &self,
        raw: &str,
        bundles: &mut BTreeMap<(usize, usize), Bundle>,
    ) -> Result<bool> {
        let unsupported = || Error::Unsupported(raw.to_owned());
        if PluginFile::of_target(raw) == Some(PluginFile::Data) {
            return Ok(false);
        }
        if is_runtime_file(raw) || raw.starts_with("dlls/") {
            return Err(unsupported());
        }
        let (base, target) = RouteTarget::split(raw).ok_or_else(unsupported)?;
        let found = self
            .pairs
            .iter()
            .enumerate()
            .filter(|(_, pair)| pair.implicit)
            .filter_map(|(pair, value)| value.index.find(base).map(|position| (pair, position)))
            .collect::<Vec<_>>();
        // A file may be in several packages: an overlay replaces all of them.
        let RouteTarget::Section(section) = target else {
            return Ok(!found.is_empty());
        };
        for (pair, position) in found {
            // The game has some files without contents.
            if self.pairs[pair].index.entries()[position].stored_size == 0 {
                continue;
            }
            let bundle = match bundles.entry((pair, position)) {
                Entry::Occupied(entry) => entry.into_mut(),
                Entry::Vacant(entry) => {
                    entry.insert(bundles_for_route(&self.root, &self.pairs[pair], position)?)
                }
            };
            if bundle.sections.iter().any(|entry| entry.name == section) {
                return Ok(true);
            }
        }
        Ok(false)
    }
}
