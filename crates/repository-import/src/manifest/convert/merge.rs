//! Joins the changes that a recipe makes to the same file, in the order of the recipe.

use std::collections::BTreeMap;
use std::collections::btree_map::Entry;

use crate::manifest::actions::{ArchiveTree, ArchiveTreeEntry, NativeAction};

/// Both changes as a single one. `None` when they cannot be joined.
pub(super) fn merge(previous: NativeAction, next: NativeAction) -> Option<NativeAction> {
    use NativeAction::{
        Archive, AreaDataScript, BbsArc, BdScript, ChangedCopy, Copy, CopyOriginal, Fac, Imgd,
        Kh1ArdResource, ListPatch, MessagePatch, RootListPatch, SpawnPoint, SynthesisPatch,
    };
    Some(match (previous, next) {
        // These write the whole file, so nothing is left of the previous change.
        (
            _,
            next @ (Copy(_) | CopyOriginal(_) | BdScript(_) | Imgd(_) | Fac(_) | SpawnPoint { .. }),
        ) => next,
        (AreaDataScript { sources: first }, AreaDataScript { sources }) => AreaDataScript {
            sources: [first, sources].concat(),
        },
        (Kh1ArdResource { sources: first }, Kh1ArdResource { sources }) => Kh1ArdResource {
            sources: [first, sources].concat(),
        },
        (
            SynthesisPatch {
                kind,
                sources: first,
            },
            SynthesisPatch {
                kind: same,
                sources,
            },
        ) if kind == same => SynthesisPatch {
            kind,
            sources: [first, sources].concat(),
        },
        (
            RootListPatch {
                kind,
                sources: first,
            },
            RootListPatch {
                kind: same,
                sources,
            },
        ) if kind == same => RootListPatch {
            kind,
            sources: [first, sources].concat(),
        },
        (
            ListPatch {
                kind,
                sources: first,
            },
            ListPatch {
                kind: same,
                sources,
            },
        ) if kind == same => ListPatch {
            kind,
            sources: [first, sources].concat(),
        },
        (
            MessagePatch {
                language,
                sources: first,
            },
            MessagePatch {
                language: same,
                sources,
            },
        ) if language == same => MessagePatch {
            language,
            sources: [first, sources].concat(),
        },
        (Archive(first), Archive(tree)) => Archive(merge_trees(first, tree)?),
        (Copy(source), Archive(changes)) => ChangedCopy { source, changes },
        (ChangedCopy { source, changes }, Archive(tree)) => ChangedCopy {
            source,
            changes: merge_trees(changes, tree)?,
        },
        (BbsArc(first), BbsArc(tree)) => BbsArc(merge_trees(first, tree)?),
        _ => return None,
    })
}

fn merge_trees(first: ArchiveTree, second: ArchiveTree) -> Option<ArchiveTree> {
    Some(ArchiveTree {
        motionset_type: second.motionset_type.or(first.motionset_type),
        entries: merge_entries([first.entries, second.entries].concat())?,
    })
}

/// Leaves one change for each entry of an archive, in the place of the first one.
pub(super) fn merge_entries(entries: Vec<ArchiveTreeEntry>) -> Option<Vec<ArchiveTreeEntry>> {
    let mut places = BTreeMap::new();
    let mut merged = Vec::<ArchiveTreeEntry>::with_capacity(entries.len());
    for entry in entries {
        match places.entry(entry.selector.clone()) {
            Entry::Vacant(place) => {
                place.insert(merged.len());
                merged.push(entry);
            }
            Entry::Occupied(place) => {
                let previous = &mut merged[*place.get()];
                previous.action = merge(previous.action.clone(), entry.action)?;
            }
        }
    }
    Some(merged)
}
