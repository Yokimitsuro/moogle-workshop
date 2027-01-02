//! The saves that are in the folder of each account of the store, without a list of all of them.
//! KHMelonMix also puts there the ones of the DS games, when the launcher of 1.5+2.5 opens it.

use std::path::{Path, PathBuf};

use crate::microsoft::folders;
use crate::place::Store;

/// A game with a folder for each account.
struct Game {
    id: &'static str,
    folder: &'static str,
    /// Where the saves are, from the folder of the account.
    saves: &'static str,
}

const COLLECTION: &str = "KINGDOM HEARTS HD 1.5+2.5 ReMIX";

const GAMES: [Game; 4] = [
    Game {
        id: "kh3-remind",
        folder: "KINGDOM HEARTS III",
        saves: "SaveGames/kh3sv2/data",
    },
    Game {
        id: "kh-melody-of-memory",
        folder: "KINGDOM HEARTS Melody of Memory",
        saves: "backup.inf",
    },
    Game {
        id: "kh-358-2-days",
        folder: COLLECTION,
        saves: "KHDAYS_WW.sav",
    },
    Game {
        id: "kh-recoded",
        folder: COLLECTION,
        saves: "KHRECODED_WW.sav",
    },
];

/// The saves of one account.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    pub game: &'static str,
    pub store: Store,
    pub name: String,
    /// A file, or a folder with several.
    pub saves: PathBuf,
}

/// `documents` are the ones that the games see.
pub fn accounts(documents: &Path) -> Vec<Account> {
    let games = GAMES.iter().flat_map(|game| {
        let steam = documents.join("My Games").join(game.folder).join("Steam");
        let epic = documents.join(game.folder).join("Epic Games Store");
        [(game, Store::Steam, steam), (game, Store::Epic, epic)]
    });
    let accounts = games.flat_map(|(game, store, folder)| {
        folders(&folder).filter_map(move |account| {
            let name = account.file_name()?.to_string_lossy().into_owned();
            let saves = account.join(game.saves);
            saves.exists().then_some(Account {
                game: game.id,
                store,
                name,
                saves,
            })
        })
    });
    accounts.collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn the_saves_of_every_game_and_store_are_found() {
        let temp = tempfile::tempdir().unwrap();
        let [kh3, melody, days, _] = &GAMES;
        let steam = temp.path().join("My Games/KINGDOM HEARTS III/Steam");
        let epic = temp.path().join("KINGDOM HEARTS III/Epic Games Store");
        for account in [steam.join("1234"), epic.join("1638")] {
            fs::create_dir_all(account.join(kh3.saves)).unwrap();
        }
        // This one has never saved.
        fs::create_dir_all(steam.join("5678")).unwrap();
        let songs = temp.path().join(melody.folder).join("Epic Games Store");
        fs::create_dir_all(songs.join("90ab")).unwrap();
        fs::write(songs.join("90ab").join(melody.saves), b"save").unwrap();
        fs::write(songs.join("systemBackup.inf"), b"settings").unwrap();
        let collection = temp.path().join("My Games").join(COLLECTION);
        let emulated = collection.join("Steam/1234");
        fs::create_dir_all(&emulated).unwrap();
        fs::write(emulated.join(days.saves), b"cartridge").unwrap();

        let found = accounts(temp.path());
        let names = found.iter().map(|it| (it.game, it.store, &*it.name));
        let expected = [
            (kh3.id, Store::Steam, "1234"),
            (kh3.id, Store::Epic, "1638"),
            (melody.id, Store::Epic, "90ab"),
            (days.id, Store::Steam, "1234"),
        ];
        assert_eq!(names.collect::<Vec<_>>(), expected);
        assert_eq!(found[0].saves, steam.join("1234").join(kh3.saves));
        assert!(accounts(&temp.path().join("nothing")).is_empty());
    }
}
