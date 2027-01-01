//! Adds a mod that was just imported to the profile of its game. It does not install anything.

use moogle_domain::{EditionId, GameId, ProfileId};
use moogle_library::{ModLibrary, PackageRecord};
use moogle_product_catalog::{
    DAYS_DS, DAYS_GAMES, DAYS_PORT, DS_EDITION, RECODED_DS, game_by_id, product_by_id,
};
use std::collections::BTreeSet;

type Result<T> = std::result::Result<T, String>;

/// The profiles that have a mod.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Prepared {
    pub profiles: Vec<ProfileId>,
    /// The player has to choose the profile, at least for one of the games.
    pub needs_choice: bool,
}

/// A mod can work in two places. It goes to the `chosen` ones, and without a choice to the ones
/// where `is_playable` says that the player has the game.
pub fn prepare(
    library: &mut ModLibrary,
    record: &PackageRecord,
    chosen: &[String],
    is_playable: &dyn Fn(&str) -> bool,
) -> Result<Prepared> {
    let mut prepared = Prepared::default();
    for game in games(library, record, chosen, is_playable) {
        let profile = match only_choice(record, &game)? {
            Some(choice) => add_to_profile(library, record, &choice)?,
            None => None,
        };
        prepared.needs_choice |= profile.is_none();
        prepared.profiles.extend(profile);
    }
    prepared.needs_choice |= prepared.profiles.is_empty();
    Ok(prepared)
}

/// The games that get the mod.
fn games(
    library: &ModLibrary,
    record: &PackageRecord,
    chosen: &[String],
    is_playable: &dyn Fn(&str) -> bool,
) -> Vec<GameId> {
    let games: BTreeSet<_> = record
        .variants
        .iter()
        .flat_map(|variant| &variant.games)
        .collect();
    if games.len() == 1 {
        return games.into_iter().cloned().collect();
    }
    // The same game in two places. The player can have one or both.
    if !games.iter().all(|game| DAYS_GAMES.contains(&game.as_str())) {
        return Vec::new();
    }
    if !chosen.is_empty() {
        let is_chosen = |game: &GameId| chosen.iter().any(|chosen| chosen == game.as_str());
        let games = games.into_iter().filter(|game| is_chosen(game));
        return games.cloned().collect();
    }
    let has_profile = |game| {
        let mut profiles = library.profiles.iter();
        profiles.any(|profile| profile.game.as_ref() == Some(game))
    };
    let mut found = games.clone();
    found.retain(|game| has_profile(game) || is_playable(game.as_str()));
    if found.is_empty() {
        found = games;
        found.retain(|game| game.as_str() == DAYS_PORT);
    }
    found.into_iter().cloned().collect()
}

pub(super) struct OnlyChoice<'a> {
    pub game: &'a GameId,
    game_name: &'static str,
    pub edition: EditionId,
    pub variant: &'a str,
}

/// The variant of a mod for a game, when there is only one.
pub(super) fn only_choice<'a>(
    record: &'a PackageRecord,
    game: &'a GameId,
) -> Result<Option<OnlyChoice<'a>>> {
    let Some((game_name, edition)) = name_and_edition(game.as_str()) else {
        return Ok(None);
    };
    let edition = EditionId::new(edition).map_err(|error| error.to_string())?;
    let mut variants = record.variants.iter().filter(|variant| {
        variant.games.contains(game)
            && (variant.editions.is_empty() || variant.editions.contains(&edition))
    });
    let (Some(variant), None) = (variants.next(), variants.next()) else {
        return Ok(None);
    };
    Ok(Some(OnlyChoice {
        game,
        game_name,
        edition,
        variant: &variant.id,
    }))
}

/// `None` when the mods of a game cannot be installed.
fn name_and_edition(game: &str) -> Option<(&'static str, &'static str)> {
    match game {
        DAYS_DS => return Some(("KINGDOM HEARTS 358/2 Days", DS_EDITION)),
        RECODED_DS => return Some(("KINGDOM HEARTS Re:coded", DS_EDITION)),
        _ => (),
    }
    let game = game_by_id(game).filter(|game| crate::play::can_install_mods(game.id))?;
    Some((game.display_name, product_by_id(game.product_id)?.edition))
}

/// Returns the profile that has the mod. It is `None` when the player has to choose.
fn add_to_profile(
    library: &mut ModLibrary,
    record: &PackageRecord,
    choice: &OnlyChoice<'_>,
) -> Result<Option<ProfileId>> {
    let profiles: Vec<_> = library
        .profiles
        .iter()
        .filter(|profile| {
            profile.game.as_ref() == Some(choice.game) && profile.edition == choice.edition
        })
        .collect();
    if profiles.len() > 1 {
        return Ok(None);
    }
    let existing = profiles.first().map(|profile| profile.id);
    if let Some(profile) = profiles.first()
        && let Some(selection) = profile
            .mods
            .iter()
            .find(|selection| selection.package.mod_id == record.key.mod_id)
    {
        // Another version stays as it is, and so does a mod that was turned off.
        return Ok((selection.package == record.key).then_some(profile.id));
    }
    let mut candidate = library.clone();
    let profile = if let Some(id) = existing {
        id
    } else {
        candidate
            .create_game_profile(
                choice.game_name,
                choice.edition.clone(),
                choice.game.clone(),
            )
            .map_err(|error| error.to_string())?
    };
    candidate
        .append_mod(profile, record.key.clone(), choice.variant)
        .map_err(|error| error.to_string())?;
    candidate
        .set_mod_enabled(profile, &record.key.mod_id, true)
        .map_err(|error| error.to_string())?;
    candidate
        .set_active_profile(profile)
        .map_err(|error| error.to_string())?;
    candidate.validate().map_err(|error| error.to_string())?;
    *library = candidate;
    Ok(Some(profile))
}

#[cfg(test)]
mod tests {
    use moogle_domain::{EditionId, GameId};

    use super::*;
    use crate::profiles::fixture::record;

    /// The profile of a mod for only one game.
    fn prepare_one(library: &mut ModLibrary, record: &PackageRecord) -> Option<ProfileId> {
        let prepared =
            prepare(library, record, &[], &|_| panic!("there is only one game")).unwrap();
        assert_eq!(prepared.needs_choice, prepared.profiles.is_empty());
        prepared.profiles.first().copied()
    }

    /// A mod with one variant for each place where 358/2 Days can be played.
    fn days_mod() -> PackageRecord {
        let mut package = record("author.days");
        let mut port = package.variants[0].clone();
        port.id = "port".into();
        port.games = vec![GameId::new(DAYS_PORT).unwrap()];
        port.editions = vec![EditionId::new("pc-days-port").unwrap()];
        let mut ds = port.clone();
        ds.id = "ds".into();
        ds.games = vec![GameId::new(DAYS_DS).unwrap()];
        ds.editions = vec![EditionId::new(DS_EDITION).unwrap()];
        package.variants = vec![port, ds];
        package
    }

    /// The games of the profiles that have the mod, with its variant.
    fn games_with_mod(library: &ModLibrary) -> Vec<(&str, &str)> {
        let profiles = library.profiles.iter();
        let found = profiles.filter_map(|profile| {
            let selection = profile.mods.first()?;
            Some((
                profile.game.as_ref()?.as_str(),
                selection.variant_id.as_str(),
            ))
        });
        found.collect()
    }

    #[test]
    fn first_import_creates_a_game_profile_and_subsequent_imports_append_enabled() {
        let mut library = ModLibrary::default();
        let first = record("author.first");
        library.import_package(first.clone()).unwrap();
        let id = prepare_one(&mut library, &first).unwrap();
        assert_eq!(library.profiles.len(), 1);
        assert_eq!(
            library.profiles[0].game.as_ref().unwrap().as_str(),
            "kh1-final-mix"
        );
        assert!(library.profiles[0].mods[0].enabled);
        let second = record("author.second");
        library.import_package(second.clone()).unwrap();
        assert_eq!(prepare_one(&mut library, &second), Some(id));
        assert_eq!(library.profiles.len(), 1);
        assert_eq!(library.profiles[0].mods.len(), 2);
        assert_eq!(library.profiles[0].mods[1].package, second.key);
        assert_eq!(library.profiles[0].mods[1].priority, 1);
        assert!(library.profiles[0].mods[1].enabled);
        library
            .set_mod_enabled(id, &first.key.mod_id, false)
            .unwrap();
        prepare_one(&mut library, &first);
        assert!(!library.profiles[0].mods[0].enabled);
        assert_eq!(library.profiles[0].mods.len(), 2);
        library.validate().unwrap();
    }

    #[test]
    fn another_game_profile_does_not_prevent_creating_the_right_default() {
        let mut library = ModLibrary::default();
        library
            .create_game_profile(
                "KH2",
                EditionId::new("pc-hd-1.5-2.5").unwrap(),
                GameId::new("kh2-final-mix").unwrap(),
            )
            .unwrap();
        let package = record("author.kh1");
        library.import_package(package.clone()).unwrap();
        assert!(prepare_one(&mut library, &package).is_some());
        assert_eq!(library.profiles.len(), 2);
        assert!(library.profiles[0].mods.is_empty());
    }

    #[test]
    fn a_game_without_installable_mods_gets_no_profile() {
        let mut package = record("author.link");
        package.variants[0].games = vec![GameId::new("kh-missing-link").unwrap()];
        package.variants[0].editions.clear();
        let mut library = ModLibrary::default();
        library.import_package(package.clone()).unwrap();
        assert_eq!(prepare_one(&mut library, &package), None);
        assert!(library.profiles.is_empty());
    }

    #[test]
    fn multiple_profiles_games_or_variants_require_a_choice() {
        let package = record("author.mod");
        let mut library = ModLibrary::default();
        library.import_package(package.clone()).unwrap();
        for name in ["First", "Second"] {
            library
                .create_game_profile(
                    name,
                    EditionId::new("pc-hd-1.5-2.5").unwrap(),
                    GameId::new("kh1-final-mix").unwrap(),
                )
                .unwrap();
        }
        assert_eq!(prepare_one(&mut library, &package), None);
        assert!(
            library
                .profiles
                .iter()
                .all(|profile| profile.mods.is_empty())
        );
        let mut multi_game = package.clone();
        multi_game.variants[0]
            .games
            .push(GameId::new("kh2-final-mix").unwrap());
        assert_eq!(prepare_one(&mut ModLibrary::default(), &multi_game), None);
        let mut multi_variant = package.clone();
        let mut alternative = package.variants[0].clone();
        alternative.id = "alternative".into();
        multi_variant.variants.push(alternative);
        assert_eq!(
            prepare_one(&mut ModLibrary::default(), &multi_variant),
            None
        );
    }

    #[test]
    fn a_mod_of_days_goes_to_the_games_that_the_player_has() {
        let package = days_mod();
        let after = |is_playable: &dyn Fn(&str) -> bool| {
            let mut library = ModLibrary::default();
            library.import_package(package.clone()).unwrap();
            let prepared = prepare(&mut library, &package, &[], is_playable).unwrap();
            assert_eq!(prepared.profiles.len(), library.profiles.len());
            assert!(!prepared.needs_choice);
            library
        };
        let (ds, port) = ((DAYS_DS, "ds"), (DAYS_PORT, "port"));
        assert_eq!(games_with_mod(&after(&|_| true)), [ds, port]);
        assert_eq!(games_with_mod(&after(&|game| game == DAYS_DS)), [ds]);
        assert_eq!(games_with_mod(&after(&|game| game == DAYS_PORT)), [port]);
        assert_eq!(games_with_mod(&after(&|_| false)), [port]);
    }

    #[test]
    fn a_mod_of_days_goes_to_the_games_that_the_player_chooses() {
        let package = days_mod();
        let (ds, port) = ((DAYS_DS, "ds"), (DAYS_PORT, "port"));
        for (chosen, expected) in [
            (&[DAYS_DS][..], &[ds][..]),
            (&[DAYS_PORT], &[port]),
            (&[DAYS_PORT, DAYS_DS], &[ds, port]),
        ] {
            let chosen: Vec<_> = chosen.iter().copied().map(str::to_owned).collect();
            let mut library = ModLibrary::default();
            library.import_package(package.clone()).unwrap();
            prepare(&mut library, &package, &chosen, &|_| panic!("chosen")).unwrap();
            assert_eq!(games_with_mod(&library), expected);
        }
    }

    #[test]
    fn a_mod_of_recoded_has_its_profile() {
        let mut package = record("author.recoded");
        package.variants[0].games = vec![GameId::new(RECODED_DS).unwrap()];
        package.variants[0].editions = vec![EditionId::new(DS_EDITION).unwrap()];
        let mut library = ModLibrary::default();
        library.import_package(package.clone()).unwrap();
        assert!(prepare_one(&mut library, &package).is_some());
        assert_eq!(games_with_mod(&library)[0].0, RECODED_DS);
    }

    #[test]
    fn a_mod_of_days_asks_when_one_game_has_several_profiles() {
        let package = days_mod();
        let mut library = ModLibrary::default();
        library.import_package(package.clone()).unwrap();
        for name in ["First", "Second"] {
            let edition = EditionId::new("pc-days-port").unwrap();
            let game = GameId::new(DAYS_PORT).unwrap();
            library.create_game_profile(name, edition, game).unwrap();
        }
        let prepared = prepare(&mut library, &package, &[], &|game| game == DAYS_DS).unwrap();
        assert_eq!(prepared.profiles.len(), 1);
        assert!(prepared.needs_choice);
        assert_eq!(games_with_mod(&library), [(DAYS_DS, "ds")]);
    }
}
