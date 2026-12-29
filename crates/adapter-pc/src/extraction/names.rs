//! The names of the files of each game. Its packages only have a digest of each name, so a file
//! that is not in these lists cannot be extracted. They have all the files of the games of today;
//! an update can add others.
//!
//! A line that ends with `/` is a folder, and the next lines are its files.

use moogle_formats_pc_package::path_hash;
use std::collections::HashMap;

use crate::games::{BBS_GAME, DDD_GAME, KH1_GAME, KH2_GAME, RECOM_GAME};

/// The name of each file, from its digest.
pub(super) fn names_of(game: &str) -> HashMap<[u8; 16], String> {
    paths(list_of(game))
        .map(|path| (path_hash(&path), path))
        .collect()
}

fn list_of(game: &str) -> &'static str {
    match game {
        KH1_GAME => include_str!("../../names/kh1.txt"),
        RECOM_GAME => include_str!("../../names/recom.txt"),
        KH2_GAME => include_str!("../../names/kh2.txt"),
        BBS_GAME => include_str!("../../names/bbs.txt"),
        DDD_GAME => include_str!("../../names/ddd.txt"),
        _ => "",
    }
}

fn paths(list: &str) -> impl Iterator<Item = String> {
    let mut folder = "";
    list.lines().filter_map(move |line| {
        if line.ends_with('/') {
            folder = line;
            return None;
        }
        Some(format!("{folder}{line}"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use moogle_domain::VirtualPath;
    use std::collections::BTreeSet;

    #[test]
    fn every_name_can_be_a_file_of_any_system() {
        for (game, count) in [
            (KH1_GAME, 3_759),
            (RECOM_GAME, 12_689),
            (KH2_GAME, 45_852),
            (BBS_GAME, 25_753),
            (DDD_GAME, 21_442),
        ] {
            let mut names = BTreeSet::new();
            for path in paths(list_of(game)) {
                assert!(VirtualPath::new(&*path).is_ok(), "{path}");
                assert!(!path.contains(['<', '>', '"', '|', '?', '*']), "{path}");
                // Windows does not make a difference between capital and small letters.
                assert!(names.insert(path.to_ascii_lowercase()), "{path} is twice");
            }
            assert_eq!(names.len(), count, "{game}");
            assert_eq!(names_of(game).len(), count, "{game}");
        }
    }
}
