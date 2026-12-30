//! The order that the player gave to the mods of the game. It is written down while a profile
//! uses another one, so it can come back.

use std::path::Path;

use super::order;
use super::workspace::{WORKSPACE, Workspace};
use crate::error::Result;

const FILE: &str = "order.txt";
/// Between two lists of names.
const SEPARATOR: &str = "\n\n";

#[derive(Default, PartialEq, Eq)]
pub(super) struct PlayerOrder {
    /// The order of the player.
    before: Vec<String>,
    /// The orders that a profile could have left in the game.
    written: Vec<Vec<String>>,
}

impl PlayerOrder {
    pub(super) fn read(root: &Path) -> Result<Self> {
        let bytes = order::read(&root.join(WORKSPACE).join(FILE))?;
        let text = String::from_utf8_lossy(&bytes);
        let names = |list: &str| list.lines().map(str::to_owned).collect::<Vec<_>>();
        let mut lists = text.split(SEPARATOR).map(names);
        Ok(Self::new(lists.next().unwrap_or_default(), lists.collect()))
    }

    pub(super) fn new(before: Vec<String>, written: Vec<Vec<String>>) -> Self {
        if written.is_empty() {
            return Self::default();
        }
        Self { before, written }
    }

    pub(super) fn is_empty(&self) -> bool {
        self.written.is_empty()
    }

    /// The same, when the game can also have the order `next`.
    pub(super) fn or(&self, before: &[String], next: &Self) -> Self {
        let written = self.written.iter().chain(&next.written);
        Self::new(before.to_vec(), written.cloned().collect())
    }

    /// The mods of the player without a profile. `listed` is what the game has now, and
    /// `present` are the mods that are in its folder.
    ///
    /// If the list is not one of ours, the player changed it later, and that counts.
    pub(super) fn names(&self, listed: &[String], present: &[String]) -> Vec<String> {
        let is_ours = |written: &Vec<String>| {
            let now = listed.iter().filter(|name| written.contains(name));
            now.eq(written.iter().filter(|name| listed.contains(name)))
        };
        let known = |name: &&String| listed.contains(name) || present.contains(name);
        let before = self.before.iter().filter(known);
        let before = before.filter(|_| self.written.iter().any(is_ours));
        let mut names = Vec::<String>::new();
        for name in before.chain(listed).chain(present) {
            if !names.contains(name) {
                names.push(name.clone());
            }
        }
        names
    }

    /// Writes it if it is different from `old`.
    pub(super) fn save(&self, workspace: &Workspace, old: &Self) -> Result<()> {
        if self == old {
            return Ok(());
        }
        let path = workspace.path.join(FILE);
        if self.is_empty() {
            return Ok(std::fs::remove_file(path)?);
        }
        order::save(&path, old.text().as_bytes(), self.text().as_bytes())
    }

    fn text(&self) -> String {
        let lists = std::iter::once(&self.before).chain(&self.written);
        let lists = lists.map(|names| names.join("\n"));
        lists.collect::<Vec<_>>().join(SEPARATOR)
    }
}
