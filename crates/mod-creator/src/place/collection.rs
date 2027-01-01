//! The mods of the HD collections. People keep their files in several ways:
//!
//! - `obj/P_EX100.mdlx`, as in the game.
//! - `original/obj/…` and `remastered/obj/…`, also inside a folder such as `kh2_first`.
//! - Any of these inside the folder of the mod.
//! - All the files of the game, with some of them changed.
//! - The folder of the videos, `KH1Movie/…`, with or without the ones around it.

use moogle_adapter_pc::video_path;
use moogle_extraction::extraction_date;
use std::cmp::Reverse;
use std::collections::BTreeMap;

use super::{
    MAX_PAK, MAX_WRAPPERS, Placed, code, ends_with_one_of, is_note, is_valid, is_valid_name,
};
use crate::folder::FolderFile;
use crate::game::GameFiles;

const PICTURES: [&str; 4] = ["jpeg", "jpg", "png", "webp"];

pub(super) fn place(game: &str, files: &[FolderFile], installed: Option<&dyn GameFiles>) -> Placed {
    let is_video = |path: &str| video_path(game, path).is_some();
    let folder = installed.map_or("", |game| folder_of_the_mod(files, &is_video, game));
    let mut placed = Placed::default();
    for file in files {
        if let Some(video) = video_path(game, &file.path) {
            if (1..=MAX_PAK).contains(&file.size) && is_valid_name(&video) {
                placed.add_known(file, video, installed);
            } else {
                placed.leave_out(file);
            }
            continue;
        }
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
fn folder_of_the_mod<'a>(
    files: &'a [FolderFile],
    is_video: &dyn Fn(&str) -> bool,
    game: &dyn GameFiles,
) -> &'a str {
    let mut found = BTreeMap::<&str, usize>::new();
    for file in files {
        let path = file.path.as_str();
        // The videos are clear in any place.
        if inside_known_folder(path).is_some() || is_video(path) {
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
    is_note(target) || !target.contains('/') && ends_with_one_of(target, &PICTURES)
}
