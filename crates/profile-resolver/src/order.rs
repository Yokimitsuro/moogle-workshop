//! Puts each mod after the ones that it needs.

use moogle_domain::ModId;
use moogle_library::{PackageKey, ProfileMod};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

/// The mod at the top of the profile is applied last, so it wins.
type Rank<'a> = (Reverse<i32>, &'a PackageKey);

fn rank(selection: &ProfileMod) -> Rank<'_> {
    (Reverse(selection.priority), &selection.package)
}

struct Node<'a> {
    selection: &'a ProfileMod,
    /// How many mods must go before this one.
    waiting: usize,
    needed_by: BTreeSet<&'a ModId>,
}

pub(crate) struct Dependencies<'a>(BTreeMap<&'a ModId, Node<'a>>);

impl<'a> Dependencies<'a> {
    pub(crate) fn new(enabled: impl Iterator<Item = &'a ProfileMod>) -> Self {
        let node = |selection: &'a ProfileMod| Node {
            selection,
            waiting: 0,
            needed_by: BTreeSet::new(),
        };
        Self(
            enabled
                .map(|selection| (&selection.package.mod_id, node(selection)))
                .collect(),
        )
    }

    /// `id` needs `dependency`. Both are enabled.
    pub(crate) fn add(&mut self, id: &'a ModId, dependency: &ModId) {
        if self.node(dependency).needed_by.insert(id) {
            self.node(id).waiting += 1;
        }
    }

    fn node(&mut self, id: &ModId) -> &mut Node<'a> {
        self.0.get_mut(id).expect("the mod is enabled")
    }

    /// The mods in order, and the ones that wait for each other. Those go at the end.
    pub(crate) fn order(mut self) -> (Vec<&'a ProfileMod>, Vec<ModId>) {
        let mut ready = self
            .0
            .values()
            .filter(|node| node.waiting == 0)
            .map(|node| (rank(node.selection), node.selection))
            .collect::<BTreeMap<_, _>>();
        let mut order = Vec::with_capacity(self.0.len());
        while let Some((_, selection)) = ready.pop_first() {
            order.push(selection);
            let node = self.0.remove(&selection.package.mod_id);
            for id in node.expect("each mod is ready once").needed_by {
                let next = self.node(id);
                next.waiting -= 1;
                if next.waiting == 0 {
                    ready.insert(rank(next.selection), next.selection);
                }
            }
        }
        let cycle = self.0.keys().map(|id| (*id).clone()).collect();
        let mut rest = self
            .0
            .into_values()
            .map(|node| node.selection)
            .collect::<Vec<_>>();
        rest.sort_by_key(|selection| rank(selection));
        order.extend(rest);
        (order, cycle)
    }
}
