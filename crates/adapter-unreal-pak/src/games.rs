//! The Unreal games, and where their files are.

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

/// A PAK file that this adapter installed. The files of the person are not.
#[must_use]
pub fn is_managed_install_path(path: &str) -> bool {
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
