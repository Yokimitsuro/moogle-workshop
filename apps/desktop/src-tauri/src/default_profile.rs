//! Import convenience only: never applies files or grants script execution permission.
use moogle_domain::{EditionId, ProfileId};
use moogle_library::{ModLibrary, PackageRecord};
use moogle_product_catalog::{game_by_id, product_by_id};
use std::collections::BTreeSet;

pub fn prepare(
    library: &mut ModLibrary,
    record: &PackageRecord,
) -> Result<Option<ProfileId>, String> {
    let games: BTreeSet<_> = record
        .variants
        .iter()
        .flat_map(|variant| &variant.games)
        .collect();
    if games.len() != 1 {
        return Ok(None);
    }
    let game_id = games.into_iter().next().expect("one game");
    let Some(game) = game_by_id(game_id.as_str()) else {
        return Ok(None);
    };
    let Some(product) = product_by_id(game.product_id) else {
        return Ok(None);
    };
    let edition = EditionId::new(product.edition).map_err(|error| error.to_string())?;
    let variants: Vec<_> = record
        .variants
        .iter()
        .filter(|variant| {
            variant.games.contains(game_id)
                && (variant.editions.is_empty() || variant.editions.contains(&edition))
        })
        .collect();
    // Multiple variants are user choices, not an excuse to guess the first one.
    if variants.len() != 1 {
        return Ok(None);
    }
    let profiles: Vec<_> = library
        .profiles
        .iter()
        .filter(|profile| profile.game.as_ref() == Some(game_id) && profile.edition == edition)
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
        // Reimport does not replace another version or re-enable an intentionally disabled mod.
        return Ok((selection.package == record.key).then_some(profile.id));
    }
    let mut candidate = library.clone();
    let profile = if let Some(id) = existing {
        id
    } else {
        candidate
            .create_game_profile(game.display_name, edition, game_id.clone())
            .map_err(|error| error.to_string())?
    };
    candidate
        .append_mod(profile, record.key.clone(), &variants[0].id)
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
    use super::*;
    use moogle_domain::{GameId, ModId};
    use moogle_library::{PackageKey, PackageVariant};
    use semver::Version;
    use std::path::PathBuf;

    fn record(name: &str) -> PackageRecord {
        PackageRecord {
            key: PackageKey {
                mod_id: ModId::new(name).unwrap(),
                version: Version::new(1, 0, 0),
            },
            path: if cfg!(windows) {
                PathBuf::from(format!(r"C:\mods\{name}.khmod"))
            } else {
                PathBuf::from(format!("/mods/{name}.khmod"))
            },
            name: name.into(),
            authors: vec!["Fixture Author".into()],
            dependencies: vec![],
            conflicts: vec![],
            variants: vec![PackageVariant {
                id: "default".into(),
                games: vec![GameId::new("kh1-final-mix").unwrap()],
                editions: vec![EditionId::new("pc-hd-1.5-2.5").unwrap()],
                operation_count: 1,
            }],
        }
    }

    #[test]
    fn first_import_creates_a_game_profile_and_subsequent_imports_append_enabled() {
        let mut library = ModLibrary::default();
        let first = record("author.first");
        library.import_package(first.clone()).unwrap();
        let id = prepare(&mut library, &first).unwrap().unwrap();
        assert_eq!(library.profiles.len(), 1);
        assert_eq!(
            library.profiles[0].game.as_ref().unwrap().as_str(),
            "kh1-final-mix"
        );
        assert!(library.profiles[0].mods[0].enabled);
        let second = record("author.second");
        library.import_package(second.clone()).unwrap();
        assert_eq!(prepare(&mut library, &second).unwrap(), Some(id));
        assert_eq!(library.profiles.len(), 1);
        assert_eq!(library.profiles[0].mods.len(), 2);
        assert_eq!(library.profiles[0].mods[1].package, second.key);
        assert_eq!(library.profiles[0].mods[1].priority, 1);
        assert!(library.profiles[0].mods[1].enabled);
        library
            .set_mod_enabled(id, &first.key.mod_id, false)
            .unwrap();
        prepare(&mut library, &first).unwrap();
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
        assert!(prepare(&mut library, &package).unwrap().is_some());
        assert_eq!(library.profiles.len(), 2);
        assert!(library.profiles[0].mods.is_empty());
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
        assert_eq!(prepare(&mut library, &package).unwrap(), None);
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
        assert_eq!(
            prepare(&mut ModLibrary::default(), &multi_game).unwrap(),
            None
        );
        let mut multi_variant = package.clone();
        let mut alternative = package.variants[0].clone();
        alternative.id = "alternative".into();
        multi_variant.variants.push(alternative);
        assert_eq!(
            prepare(&mut ModLibrary::default(), &multi_variant).unwrap(),
            None
        );
    }
}
