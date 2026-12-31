//! Writes each change of a recipe in the format of our packages.

use std::collections::{BTreeMap, BTreeSet};

use super::format::{
    PackageAction, PackageEntry, PackageEntryAction, PackageOperation, PackageOptionalGroup,
    PackageRecipe, PackageSelector, PackageTarget,
};
use super::paks;
use super::sources::Sources;
use crate::manifest::{
    ArchiveTree, LegacyMotionsetType, NativeAction, NativeAsset, NativeSelector,
};

/// The changes that are always made, and the ones that the user can turn on.
pub(super) fn operations(
    assets: &[NativeAsset],
    sources: &Sources,
) -> (Vec<PackageOperation>, Vec<PackageOptionalGroup>) {
    let mut always = Vec::new();
    let mut groups = BTreeMap::<&str, PackageOptionalGroup>::new();
    for asset in assets {
        let operation = operation(asset, sources);
        match &asset.optional {
            None => always.push(operation),
            Some(option) => groups
                .entry(&option.id)
                .or_insert_with(|| PackageOptionalGroup {
                    id: option.id.clone(),
                    name: option.name.clone(),
                    only_one_of: option.group.clone(),
                    operations: Vec::new(),
                })
                .operations
                .push(operation),
        }
    }
    (always, groups.into_values().collect())
}

/// The oldest version of the format that has everything these changes need.
pub(super) fn format_version(assets: &[NativeAsset]) -> u32 {
    let mut targets = BTreeSet::new();
    let repeats_target = !assets
        .iter()
        .all(|asset| targets.insert((&asset.package, &asset.target)));
    let mut options = assets.iter().filter_map(|asset| asset.optional.as_ref());
    if options.any(|option| option.group.is_some()) {
        6
    } else if repeats_target || uses(assets, has_several_patches) {
        5
    } else if uses(assets, |action| {
        matches!(action, NativeAction::CopyOriginal(_))
    }) {
        4
    } else if assets.iter().any(|asset| asset.optional.is_some()) {
        3
    } else if assets
        .iter()
        .any(|asset| asset.package.is_some() || !is_whole_file(&asset.action))
    {
        2
    } else {
        1
    }
}

fn is_whole_file(action: &NativeAction) -> bool {
    matches!(action, NativeAction::Copy(_) | NativeAction::AddPak(_))
}

/// Whether any change is like this, also inside the archives.
fn uses(assets: &[NativeAsset], is_match: fn(&NativeAction) -> bool) -> bool {
    fn visit(action: &NativeAction, is_match: fn(&NativeAction) -> bool) -> bool {
        let entries = match action {
            NativeAction::Archive(tree) | NativeAction::BbsArc(tree) => tree.entries.as_slice(),
            _ => &[],
        };
        is_match(action) || entries.iter().any(|entry| visit(&entry.action, is_match))
    }
    assets.iter().any(|asset| visit(&asset.action, is_match))
}

fn has_several_patches(action: &NativeAction) -> bool {
    matches!(
        action,
        NativeAction::ListPatch { sources, .. } | NativeAction::MessagePatch { sources, .. }
            if sources.len() > 1
    )
}

fn operation(asset: &NativeAsset, sources: &Sources) -> PackageOperation {
    let action = match &asset.action {
        NativeAction::Copy(source) => PackageAction::Replace(sources.content(source)),
        NativeAction::AddPak(source) => PackageAction::Add(sources.content(source)),
        NativeAction::CopyOriginal(path) => PackageAction::CopyOriginal {
            source: original(path),
        },
        NativeAction::RootListPatch {
            kind,
            sources: patches,
        } => PackageAction::ListPatchSet {
            table: kind.package_name(),
            sources: sources.contents(patches),
        },
        NativeAction::Kh1ArdResource { sources: patches } => PackageAction::ListPatchSet {
            table: "kh1_ard_resource",
            sources: sources.contents(patches),
        },
        NativeAction::SynthesisPatch {
            kind,
            sources: patches,
        } => PackageAction::ListPatchSet {
            table: kind.root_package_name(),
            sources: sources.contents(patches),
        },
        action => PackageAction::Transform {
            recipe: recipe(action, sources).expect("only archives are left at this level"),
        },
    };
    let path = match &asset.action {
        NativeAction::AddPak(source) => paks::target(source, sources),
        _ => asset.target.clone(),
    };
    PackageOperation {
        action,
        target: PackageTarget {
            path,
            partition: asset.package.clone(),
        },
        if_target_exists: asset.target_is_optional,
    }
}

/// `None` when the action does not change an archive.
fn recipe(action: &NativeAction, sources: &Sources) -> Option<PackageRecipe> {
    let (format, entries) = match action {
        NativeAction::Imgz(images) => (
            "imgz",
            images
                .iter()
                .map(|indexed| PackageEntry {
                    selector: PackageSelector::Position {
                        position: indexed.index,
                    },
                    action: PackageEntryAction::Replace(sources.content(&indexed.image.path)),
                })
                .collect(),
        ),
        NativeAction::Archive(tree) => (
            match tree.motionset_type {
                None | Some(LegacyMotionsetType::Default) => "bar_v1",
                Some(LegacyMotionsetType::Player) => "bar_v1_player",
                Some(LegacyMotionsetType::Raw) => "bar_v1_raw",
            },
            entries(tree, sources),
        ),
        NativeAction::BbsArc(tree) => ("bbs_arc", entries(tree, sources)),
        _ => return None,
    };
    Some(PackageRecipe { format, entries })
}

fn entries(tree: &ArchiveTree, sources: &Sources) -> Vec<PackageEntry> {
    tree.entries
        .iter()
        .map(|entry| PackageEntry {
            selector: match &entry.selector {
                NativeSelector::Position(position) => PackageSelector::Position {
                    position: *position,
                },
                NativeSelector::Named { kind, name } => PackageSelector::Named {
                    kind: *kind,
                    name: name.clone(),
                },
                NativeSelector::Name(name) => PackageSelector::Name { name: name.clone() },
            },
            action: entry_action(&entry.action, sources),
        })
        .collect()
}

fn entry_action(action: &NativeAction, sources: &Sources) -> PackageEntryAction {
    match action {
        NativeAction::Copy(source) => PackageEntryAction::Replace(sources.content(source)),
        NativeAction::CopyOriginal(path) => PackageEntryAction::CopyOriginal {
            source: original(path),
        },
        NativeAction::ListPatch {
            kind,
            sources: patches,
        } => PackageEntryAction::ListPatch {
            table: kind.package_name(),
            content: sources.content(&patches[0]),
            then: sources.contents(&patches[1..]),
        },
        NativeAction::MessagePatch {
            language,
            sources: patches,
        } => PackageEntryAction::MessagePatch {
            format: "kh2_system",
            language: language.package_name(),
            content: sources.content(&patches[0]),
            then: sources.contents(&patches[1..]),
        },
        NativeAction::SpawnPoint { source } => {
            PackageEntryAction::SpawnPoint(sources.content(source))
        }
        NativeAction::AreaDataScript { sources: scripts } => PackageEntryAction::AreaDataScript {
            sources: sources.contents(scripts),
        },
        NativeAction::SynthesisPatch {
            kind,
            sources: patches,
        } => PackageEntryAction::SynthesisPatch {
            format: kind.package_name(),
            sources: sources.contents(patches),
        },
        action => PackageEntryAction::Transform {
            recipe: Box::new(
                recipe(action, sources).expect("only archives are left inside an archive"),
            ),
        },
    }
}

fn original(path: &str) -> PackageTarget {
    PackageTarget {
        path: path.to_owned(),
        partition: None,
    }
}
