//! Says where each file of the folder goes in the game.

mod code;
mod collection;
mod port;
mod unreal;

use moogle_domain::VirtualPath;
use std::collections::BTreeSet;

use crate::error::Result;
use crate::folder::FolderFile;
use crate::game::{Game, GameFiles, Kind};

pub(crate) use unreal::is_pak;

/// The packages of the games do not accept larger files. The videos are outside them.
/// The games of the collections read the sizes as signed numbers.
const MAX_FILE: u64 = i32::MAX as u64;
const MAX_PAK: u64 = 16 * 1024 * 1024 * 1024;
/// How many folders can be around the ones of the game.
const MAX_WRAPPERS: usize = 3;
/// What an author keeps next to the files of the mod.
const NOT_GAME_FILES: [&str; 32] = [
    "7z", "bak", "bat", "blend", "blend1", "cmd", "csv", "docx", "exe", "fbx", "gltf", "glb",
    "htm", "html", "json", "khmod", "kra", "lnk", "md", "pdf", "ps1", "psd", "py", "rar", "rtf",
    "tmp", "txt", "url", "xcf", "yaml", "yml", "zip",
];

/// A file of the mod.
pub(crate) struct ModFile {
    /// Path inside the folder of the person.
    pub(crate) source: String,
    /// Path in the game. The PAK files keep the one of the folder.
    pub(crate) target: String,
    pub(crate) size: u64,
}

#[derive(Default)]
pub(crate) struct Placed {
    pub(crate) files: Vec<ModFile>,
    /// How many files are the same as in the game.
    pub(crate) unchanged: usize,
    /// Files that the game does not use.
    pub(crate) left_out: Vec<String>,
    /// Files for the same place as another one.
    pub(crate) repeated: Vec<String>,
    /// Files of the mod that the installed game does not have.
    pub(crate) unknown: Vec<String>,
    targets: BTreeSet<String>,
}

pub(crate) fn place(
    game: &Game,
    files: &[FolderFile],
    installed: Option<&dyn GameFiles>,
) -> Result<Placed> {
    match game.kind {
        Kind::Collection => Ok(collection::place(game.id, files, installed)),
        Kind::Port => port::place(game, files, installed),
        Kind::Unreal => Ok(unreal::place(game, files)),
    }
}

impl Placed {
    /// Two names that only differ in capital letters are the same file in Windows.
    fn add(&mut self, file: &FolderFile, target: String) -> bool {
        let is_new = self.targets.insert(target.to_lowercase());
        if is_new {
            self.files.push(ModFile {
                source: file.path.clone(),
                target,
                size: file.size,
            });
        } else {
            self.repeated.push(file.path.clone());
        }
        is_new
    }

    /// Adds a file for the installed game, which can use other capital letters.
    fn add_known(&mut self, file: &FolderFile, target: String, installed: Option<&dyn GameFiles>) {
        let known = installed.map(|game| game.find(&target));
        let target = known.clone().flatten().unwrap_or(target);
        if self.add(file, target.clone()) && known == Some(None) {
            self.unknown.push(target);
        }
    }

    /// The files are now inside this folder of the person, which ends with a slash.
    pub(crate) fn move_to(&mut self, folder: &str) {
        for file in &mut self.files {
            file.source.insert_str(0, folder);
        }
    }

    fn leave_out(&mut self, file: &FolderFile) {
        self.left_out.push(file.path.clone());
    }
}

fn is_note(target: &str) -> bool {
    ends_with_one_of(target, &NOT_GAME_FILES)
}

fn ends_with_one_of(name: &str, extensions: &[&str]) -> bool {
    let extension = name.rsplit_once('.').map(|(_, extension)| extension);
    extension.is_some_and(|extension| {
        let mut extensions = extensions.iter();
        extensions.any(|other| extension.eq_ignore_ascii_case(other))
    })
}

/// Whether the games can have a file with this name and size.
fn is_valid(target: &str, size: u64) -> bool {
    (1..=MAX_FILE).contains(&size) && is_valid_name(target)
}

fn is_valid_name(target: &str) -> bool {
    target.is_ascii()
        && !target.contains(['<', '>', '"', '|', '?', '*'])
        && target.split('/').all(|name| name.len() <= 255)
        && VirtualPath::new(target).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_can_be_as_big_as_the_games_can_read() {
        assert!(is_valid("end.dat", 1_062_959_104));
        assert!(is_valid("end.dat", MAX_FILE));
        assert!(!is_valid("end.dat", MAX_FILE + 1));
        assert!(!is_valid("end.dat", 0));
    }
}
