//! Kingdom Hearts III does not have all its saves in one file, like the others. Each slot has one,
//! in a folder of the account.

use std::path::{Path, PathBuf};

use crate::microsoft::folders;
use crate::place::Store;

pub const GAME: &str = "kh3-remind";
const NAME: &str = "KINGDOM HEARTS III";
/// Where the saves are, from the folder of the account.
const SAVES: &str = "SaveGames/kh3sv2/data";

/// The saves of one account.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    pub store: Store,
    pub name: String,
    pub folder: PathBuf,
}

/// `documents` are the ones that the game sees.
pub fn accounts(documents: &Path) -> impl Iterator<Item = Account> + use<> {
    let of = |store: Store, folder: PathBuf| {
        folders(&folder).filter_map(move |account| {
            let name = account.file_name()?.to_string_lossy().into_owned();
            let folder = account.join(SAVES);
            folder.is_dir().then_some(Account {
                store,
                name,
                folder,
            })
        })
    };
    let steam = documents.join("My Games").join(NAME).join("Steam");
    let epic = documents.join(NAME).join("Epic Games Store");
    of(Store::Steam, steam).chain(of(Store::Epic, epic))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn the_accounts_of_both_stores_are_found() {
        let temp = tempfile::tempdir().unwrap();
        let steam = temp.path().join("My Games/KINGDOM HEARTS III/Steam");
        let epic = temp.path().join("KINGDOM HEARTS III/Epic Games Store");
        for account in [steam.join("1234"), epic.join("1638")] {
            fs::create_dir_all(account.join(SAVES)).unwrap();
        }
        // This one has never saved.
        fs::create_dir_all(steam.join("5678")).unwrap();

        let found: Vec<_> = accounts(temp.path()).collect();
        let names: Vec<_> = found.iter().map(|it| (it.store, &*it.name)).collect();
        assert_eq!(names, [(Store::Steam, "1234"), (Store::Epic, "1638")]);
        assert_eq!(found[0].folder, steam.join("1234").join(SAVES));
        assert_eq!(accounts(&temp.path().join("nothing")).count(), 0);
    }
}
