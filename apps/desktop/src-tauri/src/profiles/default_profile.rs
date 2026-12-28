//! Import convenience only: never applies files or grants script execution permission.

use moogle_domain::{EditionId, ModId, ProfileId};
use moogle_library::{ModLibrary, PackageKey, PackageRecord};
use moogle_product_catalog::{game_by_id, product_by_id};
use std::cmp::Ordering;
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

/// Orders releases of one mod. Git imports are all `0.0.0+git.<commit>`, and that
/// hash carries no order, so equal precedence is decided by the latest import.
fn compare_releases(left: &PackageRecord, right: &PackageRecord) -> Ordering {
    let imported = |record: &PackageRecord| {
        std::fs::metadata(&record.path)
            .and_then(|metadata| metadata.modified())
            .ok()
    };
    left.key
        .version
        .cmp_precedence(&right.key.version)
        .then_with(|| imported(left).cmp(&imported(right)))
        .then_with(|| left.key.version.cmp(&right.key.version))
}

/// Assigns one selected release and every required dependency as one library change.
pub fn assign_with_dependencies(
    library: &mut ModLibrary,
    profile_id: ProfileId,
    key: PackageKey,
    variant_id: &str,
) -> Result<(), String> {
    let mut candidate = library.clone();
    let mut visiting = BTreeSet::new();
    assign_recursive(
        &mut candidate,
        profile_id,
        key,
        Some(variant_id),
        &mut visiting,
    )?;
    candidate.validate().map_err(|error| error.to_string())?;
    *library = candidate;
    Ok(())
}

fn assign_recursive(
    library: &mut ModLibrary,
    profile_id: ProfileId,
    key: PackageKey,
    requested_variant: Option<&str>,
    visiting: &mut BTreeSet<ModId>,
) -> Result<(), String> {
    if !visiting.insert(key.mod_id.clone()) {
        return Err(format!(
            "Dependency cycle detected while assigning {}.",
            key.mod_id
        ));
    }
    let package = library
        .packages
        .iter()
        .find(|package| package.key == key)
        .cloned()
        .ok_or_else(|| format!("Package {} {} is not imported.", key.mod_id, key.version))?;
    let profile = library
        .profiles
        .iter()
        .find(|profile| profile.id == profile_id)
        .ok_or("The selected profile no longer exists.")?;
    let game = profile
        .game
        .clone()
        .ok_or("Dependencies can only be assigned to a game profile.")?;
    let edition = profile.edition.clone();

    for dependency in package
        .dependencies
        .iter()
        .filter(|dependency| !dependency.optional)
    {
        let existing = library
            .profiles
            .iter()
            .find(|profile| profile.id == profile_id)
            .and_then(|profile| {
                profile
                    .mods
                    .iter()
                    .find(|selection| selection.package.mod_id == dependency.mod_id)
            })
            .cloned();
        let dependency_key = if let Some(selection) = &existing {
            if !dependency.requirement.matches(&selection.package.version) {
                return Err(format!(
                    "Assigned dependency {} {} does not satisfy {}.",
                    dependency.mod_id, selection.package.version, dependency.requirement
                ));
            }
            selection.package.clone()
        } else {
            library
                .packages
                .iter()
                .filter(|candidate| {
                    candidate.key.mod_id == dependency.mod_id
                        && dependency.requirement.matches(&candidate.key.version)
                })
                .max_by(|left, right| compare_releases(left, right))
                .map(|candidate| candidate.key.clone())
                .ok_or_else(|| {
                    format!(
                        "Required dependency {} {} is not imported.",
                        dependency.mod_id, dependency.requirement
                    )
                })?
        };
        let dependency_package = library
            .packages
            .iter()
            .find(|candidate| candidate.key == dependency_key)
            .expect("selected dependency came from the library");
        let dependency_variant = if let Some(selection) = &existing {
            selection.variant_id.clone()
        } else {
            let compatible = dependency_package
                .variants
                .iter()
                .filter(|variant| {
                    variant.games.contains(&game)
                        && (variant.editions.is_empty() || variant.editions.contains(&edition))
                })
                .collect::<Vec<_>>();
            if compatible.len() != 1 {
                return Err(format!(
                    "Required dependency {} needs an explicit variant choice.",
                    dependency.mod_id
                ));
            }
            compatible[0].id.clone()
        };
        assign_recursive(
            library,
            profile_id,
            dependency_key,
            Some(&dependency_variant),
            visiting,
        )?;
    }

    let existing = library
        .profiles
        .iter()
        .find(|profile| profile.id == profile_id)
        .and_then(|profile| {
            profile
                .mods
                .iter()
                .find(|selection| selection.package.mod_id == key.mod_id)
        })
        .cloned();
    match existing {
        Some(selection) if selection.package != key => {
            return Err(format!(
                "Profile already contains a different release of {}.",
                key.mod_id
            ));
        }
        Some(_) => {}
        None => library
            .append_mod(
                profile_id,
                key.clone(),
                requested_variant.ok_or("A variant must be selected for the requested mod.")?,
            )
            .map_err(|error| error.to_string())?,
    }
    library
        .set_mod_enabled(profile_id, &key.mod_id, true)
        .map_err(|error| error.to_string())?;
    visiting.remove(&key.mod_id);
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use moogle_domain::{GameId, ModId};
    use moogle_library::{PackageDependency, PackageKey, PackageVariant};
    use semver::{Version, VersionReq};
    use std::path::PathBuf;

    use super::*;

    pub(crate) fn record(name: &str) -> PackageRecord {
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
                options: Vec::new(),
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

    #[test]
    fn assignment_adds_required_dependencies_before_the_requested_mod() {
        let mut library = ModLibrary::default();
        let mut dependency_v1 = record("author.dependency");
        let mut dependency_v2 = dependency_v1.clone();
        dependency_v2.key.version = Version::new(2, 0, 0);
        dependency_v1.key.version = Version::new(1, 0, 0);
        let mut requested = record("author.requested");
        requested.dependencies.push(PackageDependency {
            mod_id: dependency_v1.key.mod_id.clone(),
            requirement: VersionReq::parse(">=2").unwrap(),
            optional: false,
        });
        for package in [&dependency_v1, &dependency_v2, &requested] {
            library.import_package(package.clone()).unwrap();
        }
        let profile = library
            .create_game_profile(
                "KH1",
                EditionId::new("pc-hd-1.5-2.5").unwrap(),
                GameId::new("kh1-final-mix").unwrap(),
            )
            .unwrap();

        assign_with_dependencies(&mut library, profile, requested.key.clone(), "default").unwrap();

        let selections = &library.profiles[0].mods;
        assert_eq!(selections.len(), 2);
        assert_eq!(selections[0].package, dependency_v2.key);
        assert_eq!(selections[0].priority, 0);
        assert!(selections[0].enabled);
        assert_eq!(selections[1].package, requested.key);
        assert_eq!(selections[1].priority, 1);
        assert!(selections[1].enabled);
        library.validate().unwrap();
    }

    #[test]
    fn git_dependencies_use_the_latest_import_instead_of_the_highest_hash() {
        let directory = tempfile::tempdir().unwrap();
        let start = std::time::SystemTime::UNIX_EPOCH;
        let release = |version: &str, imported_seconds: u64| {
            let mut package = record("author.dependency");
            package.key.version = Version::parse(version).unwrap();
            package.path = directory.path().join(format!("{imported_seconds}.khmod"));
            std::fs::File::create(&package.path)
                .unwrap()
                .set_modified(start + std::time::Duration::from_secs(imported_seconds))
                .unwrap();
            package
        };
        let older = release("0.0.0+git.ffffffffffff", 1_000);
        let newer = release("0.0.0+git.000000000abc", 2_000);
        let mut missing = release("0.0.0+git.eeeeeeeeeeee", 3_000);
        missing.path = directory.path().join("deleted.khmod");
        assert!(older.key.version > newer.key.version);

        let mut requested = record("author.requested");
        requested.dependencies.push(PackageDependency {
            mod_id: older.key.mod_id.clone(),
            requirement: VersionReq::STAR,
            optional: false,
        });
        let mut library = ModLibrary::default();
        for package in [&older, &newer, &missing, &requested] {
            library.import_package(package.clone()).unwrap();
        }
        let profile = library
            .create_game_profile(
                "KH1",
                EditionId::new("pc-hd-1.5-2.5").unwrap(),
                GameId::new("kh1-final-mix").unwrap(),
            )
            .unwrap();

        assign_with_dependencies(&mut library, profile, requested.key, "default").unwrap();
        assert_eq!(library.profiles[0].mods[0].package, newer.key);

        // A real version still wins over a later import of an older one.
        let tagged = release("1.0.0", 10);
        assert_eq!(compare_releases(&tagged, &newer), Ordering::Greater);
    }

    #[test]
    fn failed_dependency_assignment_does_not_mutate_the_profile() {
        let mut library = ModLibrary::default();
        let mut requested = record("author.requested");
        requested.dependencies.push(PackageDependency {
            mod_id: ModId::new("author.missing").unwrap(),
            requirement: VersionReq::STAR,
            optional: false,
        });
        library.import_package(requested.clone()).unwrap();
        let profile = library
            .create_game_profile(
                "KH1",
                EditionId::new("pc-hd-1.5-2.5").unwrap(),
                GameId::new("kh1-final-mix").unwrap(),
            )
            .unwrap();

        let error =
            assign_with_dependencies(&mut library, profile, requested.key, "default").unwrap_err();

        assert!(error.contains("not imported"));
        assert!(library.profiles[0].mods.is_empty());
        library.validate().unwrap();
    }
}
