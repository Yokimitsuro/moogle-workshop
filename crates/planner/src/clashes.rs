//! Finds the changes of a mod that are lost because another mod wins.

use moogle_domain::{
    ArchiveEntryAction, ArchiveRecipe, AssetPartition, AssetTarget, ModId, PatchAction,
};
use std::collections::{BTreeMap, BTreeSet};

use crate::intent::{ModIntent, sort_by_precedence};

/// One mod loses some of its changes because of another one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Clash {
    pub loser: ModId,
    pub winner: ModId,
    /// How many files of the loser do not have its changes, or not all of them.
    pub files: usize,
    /// How many files the loser changes.
    pub total: usize,
}

/// The changes that can be joined are not a clash, and neither are two equal files.
#[must_use]
pub fn find_clashes(mut mods: Vec<ModIntent>) -> Vec<Clash> {
    sort_by_precedence(&mut mods);
    let mut files: BTreeMap<File, Vec<(usize, &PatchAction)>> = BTreeMap::new();
    for (index, intent) in mods.iter().enumerate() {
        for operation in &intent.operations {
            let changes = files.entry(File::of(&operation.target)).or_default();
            changes.push((index, &operation.action));
        }
    }
    let mut totals = vec![0; mods.len()];
    let mut lost: BTreeMap<(usize, usize), usize> = BTreeMap::new();
    for changes in files.values() {
        for index in changes
            .iter()
            .map(|(index, _)| *index)
            .collect::<BTreeSet<_>>()
        {
            totals[index] += 1;
            if let Some(winner) = winner_over(index, changes) {
                *lost.entry((index, winner)).or_default() += 1;
            }
        }
    }
    lost.into_iter()
        .map(|((loser, winner), files)| Clash {
            loser: mods[loser].mod_id.clone(),
            winner: mods[winner].mod_id.clone(),
            files,
            total: totals[loser],
        })
        .collect()
}

/// The games do not care about upper and lower case.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum File<'a> {
    Path(Option<&'a AssetPartition>, String),
    Other(&'a AssetTarget),
}

impl<'a> File<'a> {
    fn of(target: &'a AssetTarget) -> Self {
        match target {
            AssetTarget::Path(path) => Self::Path(None, path.as_str().to_ascii_lowercase()),
            AssetTarget::PartitionedPath { partition, path } => {
                Self::Path(Some(partition), path.as_str().to_ascii_lowercase())
            }
            AssetTarget::Opaque { .. } => Self::Other(target),
        }
    }
}

/// `changes` are all the ones of a file, and the last one wins.
fn winner_over(index: usize, changes: &[(usize, &PatchAction)]) -> Option<usize> {
    let own = || changes.iter().filter(|(other, _)| *other == index);
    for (winner, higher) in changes.iter().rev().filter(|(other, _)| *other > index) {
        let results = own()
            .map(|(_, lower)| join(lower, higher))
            .collect::<Vec<_>>();
        if results.contains(&Joined::Same) {
            return None;
        }
        if results.contains(&Joined::Lost) {
            return Some(*winner);
        }
    }
    None
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Joined {
    /// Both do the same.
    Same,
    /// The game has the changes of the two.
    Both,
    /// Something of the lower one is lost.
    Lost,
}

fn join(lower: &PatchAction, higher: &PatchAction) -> Joined {
    use PatchAction::{Add, CopyOriginal, ListPatch, Remove, Replace, Transform};
    let same = match (lower, higher) {
        (Replace(lower) | Add(lower), Replace(higher) | Add(higher)) => {
            lower.digest == higher.digest
        }
        (CopyOriginal(lower), CopyOriginal(higher)) => lower == higher,
        (Remove, Remove) => true,
        (Transform(lower), Transform(higher)) if loses_entries(lower, higher) => false,
        (Transform(_) | Replace(_) | Add(_), Transform(_)) => return Joined::Both,
        (ListPatch { kind: lower, .. }, ListPatch { kind: higher, .. }) if lower == higher => {
            return Joined::Both;
        }
        _ => false,
    };
    if same { Joined::Same } else { Joined::Lost }
}

fn loses_entries(lower: &ArchiveRecipe, higher: &ArchiveRecipe) -> bool {
    lower.entries.iter().any(|old| {
        let mut same_entry = higher
            .entries
            .iter()
            .filter(|new| new.selector == old.selector);
        same_entry.any(|new| loses_entry(&old.action, &new.action))
    })
}

fn loses_entry(lower: &ArchiveEntryAction, higher: &ArchiveEntryAction) -> bool {
    use ArchiveEntryAction::{
        AreaDataScript, CopyOriginal, ListPatch, MessagePatch, Replace, SpawnPoint, Transform,
    };
    match (lower, higher) {
        (Replace(lower), Replace(higher))
        | (SpawnPoint { source: lower }, SpawnPoint { source: higher }) => {
            lower.digest != higher.digest
        }
        (CopyOriginal(lower), CopyOriginal(higher)) => lower != higher,
        (ListPatch { kind: lower, .. }, ListPatch { kind: higher, .. }) => lower != higher,
        (MessagePatch { kind: lower, .. }, MessagePatch { kind: higher, .. }) => lower != higher,
        (AreaDataScript { .. }, AreaDataScript { .. }) => false,
        (Transform(lower), Transform(higher)) => loses_entries(lower, higher),
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ModOperationIntent;
    use moogle_domain::{
        ArchiveEntryRecipe, ArchiveEntrySelector, ArchiveFormat, ContentRef, Digest, ListPatchKind,
        VirtualPath,
    };

    fn id(name: &str) -> ModId {
        ModId::new(name).unwrap()
    }

    fn content(owner: &str, byte: u8) -> ContentRef {
        ContentRef {
            package: id(owner),
            path: VirtualPath::new("content/file.bin").unwrap(),
            size: 1,
            digest: Digest::new([byte; 32]),
        }
    }

    fn replace(owner: &str, byte: u8) -> PatchAction {
        PatchAction::Replace(content(owner, byte))
    }

    fn entry(owner: &str, position: u32, byte: u8) -> PatchAction {
        PatchAction::Transform(ArchiveRecipe {
            format: ArchiveFormat::BarV1,
            entries: vec![ArchiveEntryRecipe {
                selector: ArchiveEntrySelector::Position(position),
                action: ArchiveEntryAction::Replace(content(owner, byte)),
            }],
        })
    }

    fn table(owner: &str) -> PatchAction {
        PatchAction::ListPatch {
            kind: ListPatchKind::Kh2Item,
            patches: vec![content(owner, 1)],
        }
    }

    fn intent(name: &str, priority: i32, changes: Vec<(&str, PatchAction)>) -> ModIntent {
        ModIntent {
            mod_id: id(name),
            priority,
            operations: changes
                .into_iter()
                .map(|(path, action)| ModOperationIntent {
                    target: AssetTarget::Path(VirtualPath::new(path).unwrap()),
                    action,
                    target_is_optional: false,
                })
                .collect(),
        }
    }

    /// The clash between two mods that change the same file.
    fn between(lower: PatchAction, higher: PatchAction) -> usize {
        find_clashes(vec![
            intent("a.low", 0, vec![("a.bin", lower)]),
            intent("a.high", 1, vec![("a.bin", higher)]),
        ])
        .len()
    }

    #[test]
    fn says_who_wins_and_in_how_many_files() {
        let low = vec![
            ("obj/A.bin", replace("a.low", 1)),
            ("obj/b.bin", replace("a.low", 1)),
            ("obj/c.bin", replace("a.low", 1)),
        ];
        let high = vec![
            ("obj/a.bin", replace("a.high", 2)),
            ("obj/b.bin", replace("a.high", 2)),
            ("obj/d.bin", replace("a.high", 2)),
        ];
        let clashes = find_clashes(vec![intent("a.high", 5, high), intent("a.low", 1, low)]);
        assert_eq!(
            clashes,
            [Clash {
                loser: id("a.low"),
                winner: id("a.high"),
                files: 2,
                total: 3
            }]
        );
    }

    #[test]
    fn equal_files_are_not_a_clash() {
        assert_eq!(between(replace("a.low", 7), replace("a.high", 7)), 0);
        assert_eq!(between(PatchAction::Remove, PatchAction::Remove), 0);
        assert_eq!(between(replace("a.low", 7), PatchAction::Remove), 1);
        // The one in the middle changes the file, but the last one brings it back.
        let clashes = find_clashes(vec![
            intent("a.first", 0, vec![("a.bin", replace("a.first", 1))]),
            intent("a.middle", 1, vec![("a.bin", replace("a.middle", 2))]),
            intent("a.last", 2, vec![("a.bin", replace("a.last", 1))]),
        ]);
        assert_eq!(clashes.len(), 1);
        assert_eq!(clashes[0].loser, id("a.middle"));
        assert_eq!(clashes[0].winner, id("a.last"));
    }

    #[test]
    fn changes_that_can_be_joined_are_not_a_clash() {
        assert_eq!(between(table("a.low"), table("a.high")), 0);
        assert_eq!(between(entry("a.low", 0, 1), entry("a.high", 1, 2)), 0);
        assert_eq!(between(replace("a.low", 1), entry("a.high", 1, 2)), 0);
    }

    #[test]
    fn the_same_part_of_a_file_is_a_clash() {
        assert_eq!(between(entry("a.low", 0, 1), entry("a.high", 0, 2)), 1);
        assert_eq!(between(entry("a.low", 0, 1), entry("a.high", 0, 1)), 0);
        assert_eq!(between(entry("a.low", 0, 1), replace("a.high", 2)), 1);
        assert_eq!(between(table("a.low"), replace("a.high", 2)), 1);
    }

    #[test]
    fn a_mod_does_not_clash_with_itself() {
        let own = vec![
            ("a.bin", replace("a.mod", 1)),
            ("a.bin", replace("a.mod", 2)),
        ];
        assert!(find_clashes(vec![intent("a.mod", 0, own)]).is_empty());
    }
}
