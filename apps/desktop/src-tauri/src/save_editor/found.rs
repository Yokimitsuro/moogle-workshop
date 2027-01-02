//! The saves that the games of this computer have.

use moogle_library::ModProfile;
use moogle_save_editor::{Backups, EditError, SaveFile};
use moogle_saved_games::{Place, Store, Vault, can_have_own_saves, kh3, microsoft};
use serde::Serialize;
use std::path::{Path, PathBuf};
use tauri::Manager as _;

use super::{FileView, Result, backups, explain, view};
use crate::library::store::app_library_store;
use crate::play::documents_of;
use crate::play::saves::vault;

#[derive(Debug, Serialize)]
pub(crate) struct Found {
    saves: Vec<FoundSaves>,
    /// Why some of them could not be read.
    problems: Vec<String>,
}

/// Where a game was bought.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
enum Origin {
    Steam,
    Epic,
    Microsoft,
}

impl From<Store> for Origin {
    fn from(store: Store) -> Self {
        match store {
            Store::Steam => Self::Steam,
            Store::Epic => Self::Epic,
        }
    }
}

#[derive(Debug, Serialize)]
pub(crate) struct FoundSaves {
    game: String,
    store: Origin,
    /// The folder of the account in the store. A family can have several.
    account: String,
    /// The name of the profile, when the saves are only for it.
    profile: Option<String>,
    file: FileView,
}

/// `roots` are the folders of the games. On Linux and Mac, each one can keep its saves apart.
#[tauri::command(async)]
pub(crate) fn find_saves(app: tauri::AppHandle, roots: Vec<String>) -> Result<Found> {
    let roots: Vec<_> = roots.into_iter().map(PathBuf::from).collect();
    let library = app_library_store(&app)?.load().map_err(explain)?;
    let documents = documents_of(&app, &roots);
    let places = places(&documents, &vault(&app)?, &library.profiles);
    let backups = backups(&app)?;
    let mut found = look(places, &backups);
    for folder in &documents {
        look_in_kh3(folder, &backups, &mut found);
    }
    // Only Windows has this store.
    if let Ok(local) = app.path().local_data_dir() {
        for player in microsoft::players(&local) {
            look_in_microsoft(&player, &backups, &mut found);
        }
    }
    Ok(found)
}

type OwnedPlace = (Place, Option<String>);

/// First the ones of the player, and then the ones of each profile.
fn places(documents: &[PathBuf], vault: &Vault, profiles: &[ModProfile]) -> Vec<OwnedPlace> {
    let places = documents.iter().flat_map(|folder| Place::all(folder));
    let own = profiles
        .iter()
        .filter(|profile| profile.own_saves)
        .filter_map(|profile| Some((profile, profile.game.as_ref()?.as_str())))
        .filter(|(_, game)| can_have_own_saves(game))
        .flat_map(|(profile, game)| {
            let places = vault.places(profile.id, game).into_iter();
            places.map(|place| (place, Some(profile.name.clone())))
        });
    places.map(|place| (place, None)).chain(own).collect()
}

fn look(places: Vec<OwnedPlace>, backups: &Backups) -> Found {
    let mut found = Found {
        saves: Vec::new(),
        problems: Vec::new(),
    };
    for (place, profile) in places {
        let files = match place.files() {
            Ok(files) => files,
            Err(error) => {
                found.problems.push(explain(error));
                continue;
            }
        };
        for path in files {
            match SaveFile::open(&path) {
                Ok(file) => found.saves.push(FoundSaves {
                    game: place.game().to_owned(),
                    store: place.store().into(),
                    account: account(&path),
                    profile: profile.clone(),
                    file: view(&file, backups),
                }),
                Err(error) => found.problems.push(explain(error)),
            }
        }
    }
    found
}

fn look_in_kh3(documents: &Path, backups: &Backups, found: &mut Found) {
    for account in kh3::accounts(documents) {
        match SaveFile::open(&account.folder) {
            Ok(file) => found.saves.push(FoundSaves {
                game: kh3::GAME.to_owned(),
                store: account.store.into(),
                account: account.name,
                profile: None,
                file: view(&file, backups),
            }),
            // It may only have the settings.
            Err(EditError::NoSaves(_)) => {}
            Err(error) => found.problems.push(explain(error)),
        }
    }
}

/// Nothing in these files says which game they are of, so all of them are tried.
fn look_in_microsoft(player: &Path, backups: &Backups, found: &mut Found) {
    let folders: Vec<_> = microsoft::folders(player).collect();
    let files = folders.iter().flat_map(|folder| SaveFile::open_all(folder));
    let saves: Vec<_> = files
        .flatten()
        .filter_map(|file| {
            let view = view(&file, backups);
            let first = view.slots.first().map(|slot| slot.game);
            Some(FoundSaves {
                game: view.game.or(first)?.to_owned(),
                store: Origin::Microsoft,
                account: player.file_name()?.to_string_lossy().into_owned(),
                profile: None,
                file: view,
            })
        })
        .collect();
    if saves.is_empty() && !folders.is_empty() {
        let player = player.display();
        found.problems.push(format!(
            "the saves of the Microsoft Store could not be read: {player}"
        ));
    }
    found.saves.extend(saves);
}

fn account(path: &Path) -> String {
    let folder = path.parent().and_then(Path::file_name);
    folder.unwrap_or_default().to_string_lossy().into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use moogle_domain::{EditionId, GameId};
    use moogle_library::ModLibrary;
    use std::fs;

    /// The file of Re:Chain of Memories before the first save: a picture with an empty list.
    fn empty_file() -> Vec<u8> {
        let list = vec![0; (0x10 + 100 * (0x158 + 0x3A30_usize)).next_multiple_of(0x400)];
        let mut file = b"\x89PNG\r\n\x1a\n".to_vec();
        for (name, data) in [(b"sqEX", &list[..]), (b"IEND", &[])] {
            file.extend(u32::try_from(data.len()).unwrap().to_be_bytes());
            file.extend(name);
            file.extend(data);
            file.extend([0; 4]);
        }
        file
    }

    #[test]
    fn the_saves_of_the_player_and_of_the_profiles_are_found() {
        const GAME: &str = "kh-re-chain-of-memories";
        let temp = tempfile::tempdir().unwrap();
        let documents = temp.path().join("Documents");
        let vault = Vault::new(temp.path().join("vault"));
        let mut library = ModLibrary::default();
        for (name, own) in [("Seed", true), ("Mods", false)] {
            let edition = EditionId::new("pc-hd-1.5-2.5").unwrap();
            let game = GameId::new(GAME).unwrap();
            let profile = library.create_game_profile(name, edition, game).unwrap();
            library.set_own_saves(profile, own).unwrap();
            let folder = vault.folder().join("profiles").join(profile.to_string());
            write(&folder.join("epic/player/KHReCoM.png"), &empty_file());
        }
        let collection = "KINGDOM HEARTS HD 1.5+2.5 ReMIX";
        let steam = documents.join("My Games").join(collection).join("Steam");
        write(&steam.join("1234/KHReCoM_WW.png"), &empty_file());
        write(&steam.join("1234/KHFM_WW.png"), b"something else");

        let places = places(&[documents], &vault, &library.profiles);
        let found = look(places, &Backups::new(temp.path().join("copies")));
        let names: Vec<_> = found
            .saves
            .iter()
            .map(|one| {
                (
                    one.game.as_str(),
                    one.account.as_str(),
                    one.profile.as_deref(),
                )
            })
            .collect();
        assert_eq!(
            names,
            [(GAME, "1234", None), (GAME, "player", Some("Seed"))]
        );
        assert_eq!(found.problems.len(), 1);
        assert!(found.problems[0].contains("KHFM_WW.png"));
    }

    #[test]
    fn the_saves_of_kh3_are_found_without_the_folders_that_have_none() {
        let temp = tempfile::tempdir().unwrap();
        let backups = Backups::new(temp.path().join("copies"));
        let steam = temp.path().join("My Games/KINGDOM HEARTS III/Steam");
        let data = |account: &str| steam.join(account).join("SaveGames/kh3sv2/data");
        // A save of the first version of the game, as a console has it.
        let mut save = vec![0; 0x94_E8F0];
        save[..8].copy_from_slice(b"S@vE\xE0\xE8\x94\0");
        write(&data("1234").join("KHIII_slot2.bin"), &save);
        write(&data("5678").join("KHIII_system.bin"), b"settings");

        let mut found = look(Vec::new(), &backups);
        look_in_kh3(temp.path(), &backups, &mut found);
        assert!(found.problems.is_empty());
        let [one] = &found.saves[..] else {
            panic!("only one account has saves");
        };
        assert_eq!((&*one.game, &*one.account), ("kh3-remind", "1234"));
        assert_eq!(one.file.slots[0].number, Some(2));
    }

    #[test]
    fn the_saves_of_the_microsoft_store_are_found() {
        let temp = tempfile::tempdir().unwrap();
        let backups = Backups::new(temp.path().join("copies"));
        let (known, other) = (temp.path().join("0009_1"), temp.path().join("0009_2"));
        // The list of PlayStation 4, that is not inside a picture.
        let list = vec![0; (100 * (0x58 + 0x3A30_usize)).next_multiple_of(0x400)];
        write(&known.join("0A/1B"), &list);
        write(&known.join("0A/container.1"), b"names");
        write(&other.join("0C/2D"), b"something else");

        let mut found = look(Vec::new(), &backups);
        for player in [&known, &other, &temp.path().join("nobody")] {
            look_in_microsoft(player, &backups, &mut found);
        }
        let saves: Vec<_> = found
            .saves
            .iter()
            .map(|one| (one.game.as_str(), one.store, one.account.as_str()))
            .collect();
        let expected = ("kh-re-chain-of-memories", Origin::Microsoft, "0009_1");
        assert_eq!(saves, [expected]);
        assert_eq!(found.problems.len(), 1);
        assert!(found.problems[0].ends_with("0009_2"));
    }

    fn write(path: &Path, bytes: &[u8]) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }
}
