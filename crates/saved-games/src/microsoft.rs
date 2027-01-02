//! The saves of the games of the Microsoft Store. Windows keeps them with the data of its apps, in
//! folders without a name that helps, and takes them to the cloud of Xbox.

use std::fs;
use std::path::{Path, PathBuf};

/// How the packages of the games start. What goes after it is the maker.
const PACKAGES: [&str; 3] = ["39EA002F.KH1.5", "39EA002F.KH2.8", "39EA002F.KH3"];
/// Where Windows keeps the saves of any game.
const SAVES: [&str; 2] = ["SystemAppData", "wgs"];

/// The folders of what each player saved. `local` is the one of Windows for the data of the apps.
#[must_use]
pub fn players(local: &Path) -> Vec<PathBuf> {
    let packages = folders(&local.join("Packages")).filter(|package| {
        let name = package.file_name().unwrap_or_default().to_string_lossy();
        PACKAGES.iter().any(|start| name.starts_with(start))
    });
    let players = packages.flat_map(|package| folders(&package.join(SAVES[0]).join(SAVES[1])));
    // One of them is for what is not finished.
    players
        .filter(|player| player.join("containers.index").is_file())
        .collect()
}

/// Each folder has the files of one game.
pub fn folders(of: &Path) -> impl Iterator<Item = PathBuf> + use<> {
    let entries = fs::read_dir(of).into_iter().flatten().flatten();
    let folders = entries.filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()));
    let mut folders: Vec<_> = folders.map(|entry| entry.path()).collect();
    folders.sort();
    folders.into_iter()
}

/// Whether the cloud of Xbox looks after this file. It would not know about a change.
#[must_use]
pub fn is_inside(path: &Path) -> bool {
    let names: Vec<_> = path.components().map(|part| part.as_os_str()).collect();
    names.windows(2).any(|names| {
        let mut pairs = names.iter().zip(SAVES);
        pairs.all(|(name, save)| name.eq_ignore_ascii_case(save))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_saves_of_these_games_are_looked_at() {
        let temp = tempfile::tempdir().unwrap();
        let package = |name: &str| temp.path().join("Packages").join(name);
        let player = |name: &str| package(name).join("SystemAppData/wgs/0009_0001");
        for name in [
            "39EA002F.KH1.52.5_n746a19ndrrjg",
            "39EA002F.OtherGame_n746a19ndrrjg",
        ] {
            fs::create_dir_all(player(name).join("0A1B")).unwrap();
            fs::write(player(name).join("containers.index"), b"").unwrap();
            fs::create_dir_all(package(name).join("SystemAppData/wgs/t")).unwrap();
        }
        let found = players(temp.path());
        assert_eq!(found, [player("39EA002F.KH1.52.5_n746a19ndrrjg")]);
        let games: Vec<_> = folders(&found[0]).collect();
        assert_eq!(games, [found[0].join("0A1B")]);
        assert!(is_inside(&games[0]));
        assert!(!is_inside(&temp.path().join("wgs/SystemAppData")));
        assert!(players(&temp.path().join("nothing")).is_empty());
    }
}
