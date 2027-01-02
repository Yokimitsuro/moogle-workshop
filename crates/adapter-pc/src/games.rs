//! The supported games, and where their files are.

use std::fs;
use std::path::Path;

pub const KH1_GAME: &str = "kh1-final-mix";
pub const RECOM_GAME: &str = "kh-re-chain-of-memories";
pub const KH2_GAME: &str = "kh2-final-mix";
pub const BBS_GAME: &str = "kh-birth-by-sleep-final-mix";
pub const DDD_GAME: &str = "kh-dream-drop-distance-hd";

pub(crate) struct Game {
    pub(crate) id: &'static str,
    edition: &'static str,
    /// The collection that is installed with the game.
    pub(crate) product: &'static str,
    /// The names of its HED and PKG files.
    pub(crate) packages: &'static [&'static str],
    /// The collection has videos that all its games share.
    pub(crate) has_theater: bool,
    /// The folder of the videos of the game, which are outside its packages.
    pub(crate) videos: &'static str,
}

pub(crate) const GAMES: [Game; 5] = [
    Game {
        id: KH1_GAME,
        edition: "pc-hd-1.5-2.5",
        product: "kh-1.5-2.5",
        packages: &[
            "kh1_first",
            "kh1_second",
            "kh1_third",
            "kh1_fourth",
            "kh1_fifth",
        ],
        has_theater: true,
        videos: "KH1Movie",
    },
    Game {
        id: RECOM_GAME,
        edition: "pc-hd-1.5-2.5",
        product: "kh-1.5-2.5",
        packages: &["Recom"],
        has_theater: true,
        videos: "KHCReSource/BIN/movie",
    },
    Game {
        id: KH2_GAME,
        edition: "pc-hd-1.5-2.5",
        product: "kh-1.5-2.5",
        packages: &[
            "kh2_first",
            "kh2_second",
            "kh2_third",
            "kh2_fourth",
            "kh2_fifth",
            "kh2_sixth",
        ],
        has_theater: true,
        videos: "KH2ReSource/zmovie",
    },
    Game {
        id: BBS_GAME,
        edition: "pc-hd-1.5-2.5",
        product: "kh-1.5-2.5",
        packages: &["bbs_first", "bbs_second", "bbs_third", "bbs_fourth"],
        has_theater: true,
        videos: "BBSReSource/movie",
    },
    Game {
        id: DDD_GAME,
        edition: "pc-hd-2.8",
        product: "kh-2.8",
        packages: &["kh3d_first", "kh3d_second", "kh3d_third", "kh3d_fourth"],
        has_theater: false,
        videos: "KH3D_ReSource/movie",
    },
];
pub(crate) const THEATER_PACKAGE: &str = "Theater";
/// The folder of the collections with the one of the packages.
const IMAGE: &str = "Image";
/// The one of the packages changes with the store and the country: Steam has `dt`, Epic has `en` and
/// the version of Japan has `jp`. These go before any other, such as a copy of the player.
const USUAL: [&str; 7] = ["dt", "en", "jp", "fr", "gr", "it", "sp"];

impl Game {
    /// The folder with the packages of the game, by its name inside `Image`. Without any, it is the
    /// usual one, so the error says what is missing.
    pub(crate) fn language(&self, root: &Path) -> String {
        let image = root.join(IMAGE);
        let first = format!("{}.hed", self.packages[0]);
        let has_packages = |name: &String| image.join(name).join(&first).is_file();
        let folders = fs::read_dir(&image).into_iter().flatten().flatten();
        let mut others: Vec<_> = folders
            .filter_map(|folder| folder.file_name().into_string().ok())
            .collect();
        others.sort();
        let mut names = USUAL.into_iter().map(str::to_owned).chain(others);
        names
            .find(has_packages)
            .unwrap_or_else(|| USUAL[0].to_owned())
    }
}

pub(crate) fn find(id: &str) -> Option<&'static Game> {
    GAMES.iter().find(|game| game.id == id)
}

/// The edition of a game, or nothing if mods cannot be installed in it.
#[must_use]
pub fn edition_for_game(id: &str) -> Option<&'static str> {
    find(id).map(|game| game.edition)
}

/// A file of the packages that belong to a supported game.
#[must_use]
pub fn is_package_path(path: &str) -> bool {
    let path = path.replace('\\', "/").to_ascii_lowercase();
    let mut names = path.split('/');
    let is_image = names.next() == Some("image") && names.next().is_some_and(|name| name != "..");
    let file = names.next().filter(|_| is_image && names.next().is_none());
    let Some((name, "hed" | "pkg")) = file.and_then(|file| file.rsplit_once('.')) else {
        return false;
    };
    let packages = GAMES.iter().flat_map(|game| game.packages);
    packages
        .chain([&THEATER_PACKAGE])
        .any(|package| package.eq_ignore_ascii_case(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_packages_can_be_in_the_folder_of_any_country() {
        let game = find(KH1_GAME).unwrap();
        for (folders, expected) in [
            (&["dt", "a copy"][..], "dt"),
            (&["en"], "en"),
            (&["jp", "melon"], "jp"),
            (&["ko"], "ko"),
            (&[], "dt"),
        ] {
            let root = tempfile::tempdir().unwrap();
            for folder in folders {
                let folder = root.path().join("Image").join(folder);
                fs::create_dir_all(&folder).unwrap();
                if !folder.ends_with("melon") {
                    fs::write(folder.join("kh1_first.hed"), b"").unwrap();
                }
            }
            assert_eq!(game.language(root.path()), expected);
        }
    }

    #[test]
    fn a_package_is_one_of_any_country() {
        for path in ["Image/en/kh1_first.pkg", "image\\JP\\Theater.hed"] {
            assert!(is_package_path(path), "{path}");
        }
        for path in [
            "Image/kh1_first.pkg",
            "Image/en/more/kh1_first.pkg",
            "Image/../kh1_first.pkg",
            "Other/en/kh1_first.pkg",
            "Image/en/Mare.pkg",
        ] {
            assert!(!is_package_path(path), "{path}");
        }
    }
}
