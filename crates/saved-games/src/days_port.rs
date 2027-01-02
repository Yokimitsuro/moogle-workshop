//! The PC port of 358/2 Days has a file as the one of the DS, with three saves. The next ones go
//! in a file for each one.

use std::path::{Path, PathBuf};

pub const GAME: &str = "kh-358-2-days-port";
const SAVES: &str = "saves/khdays.sav";
const MORE_SAVES: &str = "saves/slots";

/// What there is in the folder of the port, with the numbers of its saves.
pub fn files(root: &Path) -> Vec<(PathBuf, &'static str)> {
    let (first, more) = (root.join(SAVES), root.join(MORE_SAVES));
    let first = first.is_file().then_some((first, "1–3"));
    let more = more.is_dir().then_some((more, "4–99"));
    first.into_iter().chain(more).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn the_folder_of_more_saves_may_not_be_there() {
        let temp = tempfile::tempdir().unwrap();
        assert!(files(temp.path()).is_empty());
        fs::create_dir(temp.path().join("saves")).unwrap();
        fs::write(temp.path().join(SAVES), b"save").unwrap();
        assert_eq!(files(temp.path()), [(temp.path().join(SAVES), "1–3")]);
        fs::create_dir(temp.path().join(MORE_SAVES)).unwrap();
        assert_eq!(files(temp.path())[1].1, "4–99");
    }
}
