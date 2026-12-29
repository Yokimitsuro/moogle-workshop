//! The mods of the HD collections. People keep their files in several ways:
//!
//! - `obj/P_EX100.mdlx`, as in the game.
//! - `original/obj/…` and `remastered/obj/…`, also inside a folder such as `kh2_first`.
//! - Any of these inside the folder of the mod.
//! - All the files of the game, with some of them changed.

use moogle_adapter_pc::extraction_date;
use std::cmp::Reverse;
use std::collections::BTreeMap;

use super::{Placed, code, is_valid};
use crate::folder::FolderFile;
use crate::game::GameFiles;

/// How many folders can be around the ones of the game.
const MAX_WRAPPERS: usize = 3;
/// What an author keeps next to the files of the mod.
const NOT_GAME_FILES: [&str; 32] = [
    "7z", "bak", "bat", "blend", "blend1", "cmd", "csv", "docx", "exe", "fbx", "gltf", "glb",
    "htm", "html", "json", "khmod", "kra", "lnk", "md", "pdf", "ps1", "psd", "py", "rar", "rtf",
    "tmp", "txt", "url", "xcf", "yaml", "yml", "zip",
];
const PICTURES: [&str; 4] = ["jpeg", "jpg", "png", "webp"];

pub(super) fn place(files: &[FolderFile], installed: Option<&dyn GameFiles>) -> Placed {
    let folder = installed.map_or("", |game| folder_of_the_mod(files, game));
    let mut placed = Placed::default();
    for file in files {
        let inside = inside_known_folder(&file.path)
            .or_else(|| Some(file.path.strip_prefix(folder)?.to_owned()));
        let Some(target) = inside.map(script_in_its_folder) else {
            placed.leave_out(file);
            continue;
        };
        if file.modified == Some(extraction_date(&target)) {
            placed.unchanged += 1;
            continue;
        }
        match code::is_loaded(&target, file.size) {
            Some(true) if is_valid(&target, file.size) => {
                placed.add(file, target);
            }
            Some(_) => placed.leave_out(file),
            None => {
                let is_known = || installed.is_some_and(|game| game.find(&target).is_some());
                if !is_valid(&target, file.size) || is_for_the_author(&target) && !is_known() {
                    placed.leave_out(file);
                } else {
                    placed.add_known(file, target, installed);
                }
            }
        }
    }
    placed
}

/// The path from `original` or `remastered`, which are clear in any place.
fn inside_known_folder(path: &str) -> Option<String> {
    let mut rest = path;
    for _ in 0..=MAX_WRAPPERS {
        let (folder, inside) = rest.split_once('/')?;
        if folder.eq_ignore_ascii_case("original") {
            return Some(inside.to_owned());
        }
        if folder.eq_ignore_ascii_case("remastered") {
            return Some(format!("remastered/{inside}"));
        }
        rest = inside;
    }
    None
}

/// The first folder with files of the game. It ends with a slash, and it is empty when the mod is
/// not inside any other.
fn folder_of_the_mod<'a>(files: &'a [FolderFile], game: &dyn GameFiles) -> &'a str {
    let mut found = BTreeMap::<&str, usize>::new();
    for file in files {
        let path = file.path.as_str();
        if inside_known_folder(path).is_some() {
            continue;
        }
        let ends = path.match_indices('/').map(|(slash, _)| slash + 1);
        for end in std::iter::once(0).chain(ends).take(MAX_WRAPPERS + 1) {
            let (folder, inside) = path.split_at(end);
            let is_code = code::is_loaded(inside, file.size) == Some(true);
            if is_code || game.find(inside).is_some() {
                *found.entry(folder).or_default() += 1;
                break;
            }
        }
    }
    // Next to the mod there can be others, such as an old copy.
    let depth = |folder: &str| folder.matches('/').count();
    let best = found
        .into_iter()
        .min_by_key(|(folder, count)| (depth(folder), Reverse(*count)));
    best.map_or("", |(folder, _)| folder)
}

/// A loose script is for the folder of the scripts.
fn script_in_its_folder(target: String) -> String {
    let is_loose = !target.contains('/') && target.to_ascii_lowercase().ends_with(".lua");
    if is_loose {
        format!("scripts/{target}")
    } else {
        target
    }
}

/// Notes, projects of other programs and the pictures of the mod.
fn is_for_the_author(target: &str) -> bool {
    let extension = target
        .rsplit_once('.')
        .map(|(_, extension)| extension.to_ascii_lowercase());
    extension.is_some_and(|extension| {
        let is_loose = !target.contains('/');
        NOT_GAME_FILES.contains(&extension.as_str())
            || is_loose && PICTURES.contains(&extension.as_str())
    })
}
