//! The mods of the Unreal games: PAK files, or files of the game that will go inside a new one.

use moogle_adapter_unreal_pak::project_of;
use moogle_domain::VirtualPath;
use moogle_extraction::extraction_date;
use std::collections::BTreeSet;

use super::{MAX_FILE, MAX_PAK, MAX_WRAPPERS, Placed, is_note};
use crate::folder::FolderFile;
use crate::game::Game;

/// Unreal keeps each thing in several files, with the same name and one of these endings.
const PARTS: [&str; 5] = ["uasset", "umap", "uexp", "ubulk", "uptnl"];

pub(super) fn place(game: &Game, files: &[FolderFile]) -> Placed {
    let project = project_of(game.id).unwrap_or_default();
    let mut placed = Placed::default();
    let mut unchanged = Vec::new();
    let mut changed = BTreeSet::new();
    for file in files {
        if is_pak(&file.path) {
            if is_usable(&file.path, file.size, MAX_PAK) {
                placed.add(file, file.path.clone());
            } else {
                placed.leave_out(file);
            }
            continue;
        }
        let Some(target) = inside_the_game(&file.path, project) else {
            placed.leave_out(file);
            continue;
        };
        if file.modified == Some(extraction_date(target)) {
            unchanged.push((file, target));
        } else if is_usable(target, file.size, MAX_FILE) && !is_note(target) {
            changed.extend(thing_of(target));
            placed.add(file, target.to_owned());
        } else {
            placed.leave_out(file);
        }
    }
    // The other parts of a thing go with the one that changed, so they always match.
    for (file, target) in unchanged {
        let goes = thing_of(target).is_some_and(|thing| changed.contains(&thing));
        if goes && is_usable(target, file.size, MAX_FILE) {
            placed.add(file, target.to_owned());
        } else {
            placed.unchanged += 1;
        }
    }
    placed
}

/// A file that the game loads as it is.
pub(crate) fn is_pak(path: &str) -> bool {
    path.to_ascii_lowercase().ends_with(".pak")
}

fn is_usable(path: &str, size: u64, limit: u64) -> bool {
    (1..=limit).contains(&size) && VirtualPath::new(path).is_ok()
}

/// The path from the folder of the game, or from the one of the engine. They can be inside others.
fn inside_the_game<'a>(path: &'a str, project: &str) -> Option<&'a str> {
    let ends = path.match_indices('/').map(|(slash, _)| slash + 1);
    let starts: Vec<_> = std::iter::once(0)
        .chain(ends)
        .take(MAX_WRAPPERS + 1)
        .collect();
    let from = |folder: &str| {
        let mut starts = starts.iter().rev();
        starts.find_map(|start| {
            let inside = &path[*start..];
            let (first, _) = inside.split_once('/')?;
            first.eq_ignore_ascii_case(folder).then_some(inside)
        })
    };
    from(project).or_else(|| from("Engine"))
}

/// The name without the ending, or nothing when the file is alone.
fn thing_of(path: &str) -> Option<String> {
    let (name, ending) = path.rsplit_once('.')?;
    let is_part = PARTS.iter().any(|part| ending.eq_ignore_ascii_case(part));
    is_part.then(|| name.to_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_folder_of_the_game_can_be_inside_others() {
        let inside = |path| inside_the_game(path, "KINGDOM HEARTS III");
        let map = "KINGDOM HEARTS III/Content/map.umap";
        for path in [
            map,
            "Mod/KINGDOM HEARTS III/Content/map.umap",
            "KINGDOM HEARTS III/KINGDOM HEARTS III/Content/map.umap",
        ] {
            assert_eq!(inside(path), Some(map), "{path}");
        }
        assert_eq!(
            inside("Engine/Content/a.uasset"),
            Some("Engine/Content/a.uasset")
        );
        assert_eq!(inside("KINGDOM HEARTS III.txt"), None);
        assert_eq!(inside("Content/map.umap"), None);
        assert_eq!(inside("a/b/c/d/KINGDOM HEARTS III/Content/map.umap"), None);
    }
}
