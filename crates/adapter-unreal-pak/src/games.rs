//! The Unreal games, and where their files are.

use moogle_transaction::SharedFile;

pub const BBS_02_GAME: &str = "kh-0.2-birth-by-sleep";
pub const KH3_GAME: &str = "kh3-remind";

pub(crate) struct Game {
    pub(crate) id: &'static str,
    edition: &'static str,
    /// The product that is installed with the game.
    pub(crate) product: &'static str,
    /// The folder of the PAK files. The mods go in `~mods`, inside it.
    pub(crate) paks: &'static str,
}

const GAMES: [Game; 2] = [
    Game {
        id: BBS_02_GAME,
        edition: "pc-hd-2.8",
        product: "kh-2.8",
        paks: "KINGDOM HEARTS 0.2 Birth by Sleep/Content/Paks",
    },
    Game {
        id: KH3_GAME,
        edition: "pc-kh3-remind",
        product: "kh3",
        paks: "KINGDOM HEARTS III/Content/Paks",
    },
];

pub(crate) fn find(id: &str) -> Option<&'static Game> {
    GAMES.iter().find(|game| game.id == id)
}

/// The edition of a game, or nothing if it is not an Unreal game.
#[must_use]
pub fn edition_for_game(id: &str) -> Option<&'static str> {
    find(id).map(|game| game.edition)
}

/// The folder where the game has its own files, which is also the first one of their paths.
#[must_use]
pub fn project_of(id: &str) -> Option<&'static str> {
    find(id)?.paks.split('/').next()
}

/// The folders of the videos, which are not inside the PAK files.
const MOVIE_FOLDERS: [&str; 2] = ["CriMovie", "Movies"];
const MOVIE_EXTENSIONS: [&str; 2] = ["usm", "mp4"];

/// Where a game has a video. `path` can start in any folder of the game, or have others before.
/// Any other file gives nothing.
#[must_use]
pub fn movie_path(id: &str, path: &str) -> Option<String> {
    let project = project_of(id)?;
    let (folders, file) = path.rsplit_once('/')?;
    let (_, extension) = file.rsplit_once('.')?;
    find_name(&MOVIE_EXTENSIONS, extension)?;
    let folders: Vec<_> = folders.split('/').collect();
    let (place, folder) = folders
        .iter()
        .enumerate()
        .rev()
        .find_map(|(place, folder)| Some((place, find_name(&MOVIE_FOLDERS, folder)?)))?;
    let inside = folders[place + 1..].iter().copied().chain([file]);
    let inside = inside.collect::<Vec<_>>().join("/");
    Some(format!("{project}/Content/{folder}/{inside}"))
}

fn find_name(names: &[&'static str], name: &str) -> Option<&'static str> {
    let mut names = names.iter().copied();
    names.find(|known| known.eq_ignore_ascii_case(name))
}

/// Whether a path of the installation is a video of one of these games.
#[must_use]
pub fn is_movie(path: &str) -> bool {
    let path = path.replace('\\', "/");
    let mut places = GAMES.iter().filter_map(|game| movie_path(game.id, &path));
    places.any(|place| place.eq_ignore_ascii_case(&path))
}

/// Checking the game in its store writes the videos again. Those stay when the mods are removed.
#[must_use]
pub fn shared_file(path: &str) -> Option<SharedFile> {
    is_movie(path).then_some(SharedFile::Settings)
}

/// A file that this adapter can install. The other PAK files of `~mods` are of the person.
#[must_use]
pub fn is_managed_install_path(path: &str) -> bool {
    if is_movie(path) {
        return true;
    }
    let path = path.replace('\\', "/").to_ascii_lowercase();
    let mut folders = GAMES
        .iter()
        .map(|game| format!("{}/~mods/", game.paks.to_ascii_lowercase()));
    let Some(file) = folders.find_map(|folder| path.strip_prefix(&folder)) else {
        return false;
    };
    let is_allowed = |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.');
    file.starts_with("moogle_") && file.ends_with("_p.pak") && file.bytes().all(is_allowed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_video_can_be_in_other_folders() {
        const PLACE: &str = "KINGDOM HEARTS 0.2 Birth by Sleep/Content/CriMovie/main/dt/a.usm";
        for path in [
            PLACE,
            "Content/CriMovie/main/dt/a.usm",
            "crimovie/main/dt/a.usm",
            "Movies/CriMovie/main/dt/a.usm",
            "My mod/Content/CriMovie/main/dt/a.usm",
        ] {
            assert_eq!(
                movie_path(BBS_02_GAME, path).as_deref(),
                Some(PLACE),
                "{path}"
            );
        }
        assert!(is_movie(PLACE));
        assert!(is_movie(&PLACE.replace('/', "\\")));
        assert_eq!(
            movie_path(KH3_GAME, "Movies/logo.MP4").as_deref(),
            Some("KINGDOM HEARTS III/Content/Movies/logo.MP4")
        );
    }

    #[test]
    fn other_files_are_not_videos() {
        for path in [
            "a.usm",
            "CriMovie",
            "dt/a.usm",
            "CriMovie/run.exe",
            "CriMovie/readme",
            "Content/Paks/a.pak",
        ] {
            assert_eq!(movie_path(BBS_02_GAME, path), None, "{path}");
        }
        assert_eq!(movie_path("kh2-final-mix", "Movies/a.mp4"), None);
        assert!(!is_movie("Content/Movies/a.mp4"));
        assert!(!is_movie("KINGDOM HEARTS III/Content/Movies/../../a.exe"));
    }
}
