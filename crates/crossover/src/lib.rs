//! On a Mac, CrossOver runs the Windows games. It keeps them in folders called bottles, and each
//! one has its own Windows disk.

use moogle_domain::{GameCommand, HostPlatform};
use std::ffi::OsString;
use std::path::{Component, Path, PathBuf};

const BOTTLES: &str = "Library/Application Support/CrossOver/Bottles";
/// The disk `C:` of a bottle, and the list with all its disks.
const DISK: &str = "drive_c";
const DISKS: &str = "dosdevices";
const APPLICATIONS: [&str; 2] = ["CrossOver.app", "CrossOver Preview.app"];
const PROGRAM: &str = "Contents/SharedSupport/CrossOver/bin/wine";
const MAX_BOTTLES: usize = 256;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bottle {
    folder: PathBuf,
}

impl Bottle {
    /// All the bottles of the player. Only a Mac has them.
    #[must_use]
    pub fn all(host: &HostPlatform) -> Vec<Self> {
        let home = dirs::home_dir().filter(|_| matches!(host, HostPlatform::MacOs));
        home.map_or_else(Vec::new, |home| Self::in_folder(&home.join(BOTTLES)))
    }

    fn in_folder(folder: &Path) -> Vec<Self> {
        let entries = std::fs::read_dir(folder).into_iter().flatten();
        let folders = entries.filter_map(|entry| Some(entry.ok()?.path()));
        let mut bottles = folders
            .filter(|folder| folder.join(DISK).is_dir())
            .take(MAX_BOTTLES)
            .map(|folder| Self { folder })
            .collect::<Vec<_>>();
        bottles.sort_by(|left, right| left.folder.cmp(&right.folder));
        bottles
    }

    /// The bottle that has a file in its disk.
    #[must_use]
    pub fn around(path: &Path) -> Option<Self> {
        let disk = path
            .ancestors()
            .find(|folder| folder.file_name().is_some_and(|name| name == DISK))?;
        let folder = disk.parent()?.to_owned();
        Some(Self { folder })
    }

    /// The name that CrossOver shows.
    #[must_use]
    pub fn name(&self) -> OsString {
        self.folder.file_name().unwrap_or_default().to_owned()
    }

    /// A folder of the disk `C:`.
    #[must_use]
    pub fn disk(&self) -> PathBuf {
        self.folder.join(DISK)
    }

    /// Where a path of Windows is on the Mac.
    fn real_path(&self, written: &str) -> Option<PathBuf> {
        let (letter, rest) = written.split_once(':')?;
        let letter = letter.to_ascii_lowercase();
        if letter.len() != 1 || !letter.bytes().all(|byte| byte.is_ascii_lowercase()) {
            return None;
        }
        let rest = PathBuf::from(rest.replace('\\', "/"));
        let mut parts = rest.components();
        if parts.next() != Some(Component::RootDir) {
            return None;
        }
        if !parts
            .clone()
            .all(|part| matches!(part, Component::Normal(_)))
        {
            return None;
        }
        // Without repeated separators.
        let rest = parts.collect::<PathBuf>();
        let disk = match letter.as_str() {
            "c" => self.disk(),
            _ => self.folder.join(DISKS).join(format!("{letter}:")),
        };
        let disk = disk.canonicalize().ok()?;
        Some(disk.join(rest))
    }

    /// Prepares the command that runs something in this bottle.
    #[must_use]
    pub fn command(&self, arguments: Vec<OsString>) -> Option<GameCommand> {
        Some(GameCommand {
            program: program()?,
            arguments,
            variables: vec![("CX_BOTTLE", self.name())],
            flatpak: None,
        })
    }
}

/// A path that a file of a launcher has inside. The launchers of a bottle write the ones of
/// their Windows.
#[must_use]
pub fn real_path(file: &Path, written: &str) -> Option<PathBuf> {
    let in_bottle = Bottle::around(file).and_then(|bottle| bottle.real_path(written));
    in_bottle.or_else(|| Some(PathBuf::from(written)).filter(|path| path.is_absolute()))
}

/// The program of CrossOver that runs the ones of Windows.
fn program() -> Option<PathBuf> {
    let system = PathBuf::from("/Applications");
    let own = dirs::home_dir().map(|home| home.join("Applications"));
    [Some(system), own]
        .into_iter()
        .flatten()
        .flat_map(|folder| APPLICATIONS.map(|name| folder.join(name).join(PROGRAM)))
        .find(|program| program.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bottle(folder: &Path, name: &str) -> Bottle {
        let folder = folder.join(name);
        std::fs::create_dir_all(folder.join(DISK).join("Games")).unwrap();
        Bottle { folder }
    }

    #[test]
    fn only_the_folders_with_a_disk_are_bottles() {
        let temp = tempfile::tempdir().unwrap();
        let steam = bottle(temp.path(), "Steam");
        let epic = bottle(temp.path(), "Epic Games");
        std::fs::create_dir(temp.path().join("other")).unwrap();
        assert_eq!(Bottle::in_folder(temp.path()), [epic, steam.clone()]);
        assert_eq!(steam.name(), "Steam");
        assert!(Bottle::in_folder(&temp.path().join("missing")).is_empty());
        assert!(Bottle::all(&HostPlatform::Windows).is_empty());
    }

    #[test]
    fn the_bottle_of_a_file_is_found() {
        let temp = tempfile::tempdir().unwrap();
        let bottle = bottle(temp.path(), "KH");
        let game = bottle.disk().join("Games/KH2.exe");
        assert_eq!(Bottle::around(&game), Some(bottle));
        assert_eq!(Bottle::around(temp.path()), None);
    }

    #[test]
    fn the_paths_of_windows_are_found_on_the_mac() {
        let temp = tempfile::tempdir().unwrap();
        let bottle = bottle(temp.path(), "KH");
        let disk = bottle.disk().canonicalize().unwrap();
        let real = |written: &str| bottle.real_path(written);
        assert_eq!(real(r"C:\Games\KH 1.5"), Some(disk.join("Games/KH 1.5")));
        assert_eq!(real("c:/Games"), Some(disk.join("Games")));
        let clean = real(r"C:\\Games\\KH").unwrap();
        assert_eq!(clean.as_os_str(), disk.join("Games").join("KH"));
        for bad in [
            r"C:\Games\..\..\other",
            r"C:Games",
            r"\\server\Games",
            r"Q:\Games",
            "Games",
            "",
        ] {
            assert_eq!(real(bad), None, "{bad}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn the_other_disks_are_links() {
        let temp = tempfile::tempdir().unwrap();
        let bottle = bottle(temp.path(), "KH");
        let external = temp.path().join("External");
        std::fs::create_dir_all(external.join("SteamLibrary")).unwrap();
        let disks = bottle.folder.join(DISKS);
        std::fs::create_dir(&disks).unwrap();
        std::os::unix::fs::symlink(&external, disks.join("d:")).unwrap();
        let file = bottle.disk().join("libraryfolders.vdf");
        let expected = external.canonicalize().unwrap().join("SteamLibrary");
        assert_eq!(real_path(&file, r"D:\SteamLibrary"), Some(expected));
        assert_eq!(real_path(&file, "/Games"), Some("/Games".into()));
        assert_eq!(real_path(temp.path(), r"D:\SteamLibrary"), None);
    }
}
