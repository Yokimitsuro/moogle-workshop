//! Changes whose files are not in the repository.

use std::fs;
use std::path::Path;

use crate::files::repository_path;
use crate::manifest::{ArchiveTree, NativeAction, NativeAsset};

/// Leaves out the changes that need a file that the repository does not have. Returns whether
/// there were any.
pub(crate) fn leave_out(root: &Path, assets: &mut Vec<NativeAsset>) -> bool {
    let mut files = Files {
        root,
        missing: false,
    };
    assets.retain_mut(|asset| files.keep(&mut asset.action));
    files.missing
}

struct Files<'a> {
    root: &'a Path,
    missing: bool,
}

impl Files<'_> {
    fn has(&mut self, name: &str) -> bool {
        let found = fs::symlink_metadata(repository_path(self.root, name)).is_ok();
        self.missing |= !found;
        found
    }

    /// Whether anything is left to do after leaving out the missing files.
    fn keep(&mut self, action: &mut NativeAction) -> bool {
        match action {
            NativeAction::Copy(source)
            | NativeAction::AddPak(source)
            | NativeAction::BdScript(source)
            | NativeAction::SpawnPoint { source } => self.has(source),
            NativeAction::ListPatch { sources, .. }
            | NativeAction::MessagePatch { sources, .. }
            | NativeAction::RootListPatch { sources, .. }
            | NativeAction::AreaDataScript { sources }
            | NativeAction::SynthesisPatch { sources, .. }
            | NativeAction::Kh1ArdResource { sources } => {
                sources.retain(|source| self.has(source));
                !sources.is_empty()
            }
            NativeAction::Imgd(image) => self.has(&image.path),
            // Its images go one after another, so all of them are needed.
            NativeAction::Fac(images) => images.iter().all(|image| self.has(&image.path)),
            NativeAction::Imgz(images) => {
                images.retain(|indexed| self.has(&indexed.image.path));
                !images.is_empty()
            }
            NativeAction::Archive(tree) | NativeAction::BbsArc(tree) => self.keep_tree(tree),
            NativeAction::ChangedCopy { source, changes } => {
                let has_changes = self.keep_tree(changes);
                match (self.has(source), has_changes) {
                    (true, true) => {}
                    (true, false) => *action = NativeAction::Copy(source.clone()),
                    (false, true) => *action = NativeAction::Archive(changes.clone()),
                    (false, false) => return false,
                }
                true
            }
            NativeAction::CopyOriginal(_) => true,
        }
    }

    fn keep_tree(&mut self, tree: &mut ArchiveTree) -> bool {
        tree.entries
            .retain_mut(|entry| self.keep(&mut entry.action));
        !tree.entries.is_empty()
    }
}
