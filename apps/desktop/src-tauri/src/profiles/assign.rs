//! Adds a mod to a profile, together with the mods that it needs.

use moogle_domain::{EditionId, GameId, ModId, ProfileId};
use moogle_library::{
    LibraryError, ModLibrary, PackageDependency, PackageKey, PackageRecord, ProfileMod,
};
use std::cmp::Ordering;
use std::collections::BTreeSet;

/// If something fails, the library does not change.
pub fn assign_with_dependencies(
    library: &mut ModLibrary,
    profile_id: ProfileId,
    key: PackageKey,
    variant_id: &str,
) -> Result<(), String> {
    change(library, profile_id, |assignment| {
        assignment.add(key, variant_id)
    })
}

/// The same, and the optional mods go below it. The first one that it names goes at the bottom.
pub fn assign_with_optional(
    library: &mut ModLibrary,
    profile_id: ProfileId,
    key: PackageKey,
    variant_id: &str,
) -> Result<(), String> {
    let mut packages = library.packages.iter();
    let package = packages.find(|package| package.key == key);
    let needed = package.map_or_else(Vec::new, |package| package.dependencies.clone());
    change(library, profile_id, |assignment| {
        // Each one is added below the ones before.
        assignment.add(key, variant_id)?;
        for dependency in needed.iter().rev().filter(|needed| needed.optional) {
            let (key, variant_id) = assignment.choose(dependency)?;
            assignment.add(key, &variant_id)?;
        }
        Ok(())
    })
}

fn change(
    library: &mut ModLibrary,
    profile_id: ProfileId,
    assign: impl FnOnce(&mut Assignment) -> Result<(), String>,
) -> Result<(), String> {
    let profile = library
        .profiles
        .iter()
        .find(|profile| profile.id == profile_id)
        .ok_or("The selected profile no longer exists.")?;
    let mut assignment = Assignment {
        profile: profile_id,
        game: profile
            .game
            .clone()
            .ok_or("Dependencies can only be assigned to a game profile.")?,
        edition: profile.edition.clone(),
        library: library.clone(),
        visiting: BTreeSet::new(),
    };
    assign(&mut assignment)?;
    assignment
        .library
        .validate()
        .map_err(|error| error.to_string())?;
    *library = assignment.library;
    Ok(())
}

/// Adds to a profile what a mod of it needs and is not there yet, for example because a new
/// version needs more. It is on only if the mod is on, and nothing else of the profile changes.
pub fn add_missing_dependencies(
    library: &mut ModLibrary,
    profile_id: ProfileId,
    mod_id: &ModId,
) -> Result<(), String> {
    let selections = |library: &ModLibrary| {
        let profile = library.profiles.iter().find(|item| item.id == profile_id);
        profile.map_or_else(Vec::new, |profile| profile.mods.clone())
    };
    let before = selections(library);
    let selection = before
        .iter()
        .find(|selection| selection.package.mod_id == *mod_id)
        .ok_or("The mod is not in the profile.")?;
    let mut candidate = library.clone();
    assign_with_dependencies(
        &mut candidate,
        profile_id,
        selection.package.clone(),
        &selection.variant_id,
    )?;
    for assigned in selections(&candidate) {
        let id = &assigned.package.mod_id;
        let old = before.iter().find(|old| old.package.mod_id == *id);
        candidate
            .set_mod_enabled(profile_id, id, old.unwrap_or(selection).enabled)
            .map_err(|error| error.to_string())?;
    }
    *library = candidate;
    Ok(())
}

/// Turns options of a mod on or off in a profile. The ones that the mod does not have are ignored.
pub fn set_options(
    library: &mut ModLibrary,
    profile_id: ProfileId,
    mod_id: &ModId,
    options: &[(String, bool)],
) -> Result<(), String> {
    for (option, is_on) in options {
        match library.set_mod_option_enabled(profile_id, mod_id, option, *is_on) {
            Ok(()) | Err(LibraryError::UnknownOption { .. }) => {}
            Err(error) => return Err(error.to_string()),
        }
    }
    Ok(())
}

struct Assignment {
    library: ModLibrary,
    profile: ProfileId,
    game: GameId,
    edition: EditionId,
    /// The mods that are being added, to notice when two of them need each other.
    visiting: BTreeSet<ModId>,
}

impl Assignment {
    fn add(&mut self, key: PackageKey, variant_id: &str) -> Result<(), String> {
        if !self.visiting.insert(key.mod_id.clone()) {
            return Err(format!(
                "Dependency cycle detected while assigning {}.",
                key.mod_id
            ));
        }
        let package = self
            .library
            .packages
            .iter()
            .find(|package| package.key == key)
            .ok_or_else(|| format!("Package {} {} is not imported.", key.mod_id, key.version))?;
        let required = package
            .dependencies
            .iter()
            .filter(|dependency| !dependency.optional)
            .cloned()
            .collect::<Vec<_>>();
        for dependency in required {
            let (key, variant_id) = self.choose(&dependency)?;
            self.add(key, &variant_id)?;
        }
        match self.selected(&key.mod_id) {
            Some(selection) if selection.package != key => {
                return Err(format!(
                    "Profile already contains a different release of {}.",
                    key.mod_id
                ));
            }
            Some(_) => {}
            None => self
                .library
                .append_mod(self.profile, key.clone(), variant_id)
                .map_err(|error| error.to_string())?,
        }
        self.library
            .set_mod_enabled(self.profile, &key.mod_id, true)
            .map_err(|error| error.to_string())?;
        self.visiting.remove(&key.mod_id);
        Ok(())
    }

    /// The mod in the profile, if it is already there.
    fn selected(&self, mod_id: &ModId) -> Option<&ProfileMod> {
        self.library
            .profiles
            .iter()
            .find(|profile| profile.id == self.profile)?
            .mods
            .iter()
            .find(|selection| selection.package.mod_id == *mod_id)
    }

    /// The version and the variant of a mod that another one needs. The ones in the profile
    /// come first, and then the newest version.
    fn choose(&self, dependency: &PackageDependency) -> Result<(PackageKey, String), String> {
        if let Some(selection) = self.selected(&dependency.mod_id) {
            if !dependency.requirement.matches(&selection.package.version) {
                return Err(format!(
                    "Assigned dependency {} {} does not satisfy {}.",
                    dependency.mod_id, selection.package.version, dependency.requirement
                ));
            }
            return Ok((selection.package.clone(), selection.variant_id.clone()));
        }
        let package = self
            .library
            .packages
            .iter()
            .filter(|package| {
                package.key.mod_id == dependency.mod_id
                    && dependency.requirement.matches(&package.key.version)
            })
            .max_by(|left, right| compare_releases(left, right))
            .ok_or_else(|| {
                format!(
                    "Required dependency {} {} is not imported.",
                    dependency.mod_id, dependency.requirement
                )
            })?;
        let mut compatible = package.variants.iter().filter(|variant| {
            variant.games.contains(&self.game)
                && (variant.editions.is_empty() || variant.editions.contains(&self.edition))
        });
        match (compatible.next(), compatible.next()) {
            (Some(variant), None) => Ok((package.key.clone(), variant.id.clone())),
            _ => Err(format!(
                "Required dependency {} needs an explicit variant choice.",
                dependency.mod_id
            )),
        }
    }
}

/// Which version is newer. The ones from Git only have a commit, so the last import is the
/// newest.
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

#[cfg(test)]
mod tests {
    use moogle_domain::{EditionId, GameId, ModId};
    use semver::{Version, VersionReq};

    use super::*;
    use crate::profiles::fixture::record;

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
            url: None,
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
            url: None,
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
            url: None,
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
    #[test]
    fn a_new_version_brings_what_it_needs_without_turning_anything_on() {
        for enabled in [true, false] {
            let mut library = ModLibrary::default();
            let [present, new] = ["author.present", "author.new"].map(record);
            let mut requested = record("author.requested");
            for package in [&present, &new, &requested] {
                library.import_package(package.clone()).unwrap();
            }
            let profile = library
                .create_game_profile(
                    "KH1",
                    EditionId::new("pc-hd-1.5-2.5").unwrap(),
                    GameId::new("kh1-final-mix").unwrap(),
                )
                .unwrap();
            for package in [&present, &requested] {
                library
                    .append_mod(profile, package.key.clone(), "default")
                    .unwrap();
            }
            library
                .set_mod_enabled(profile, &requested.key.mod_id, enabled)
                .unwrap();
            for needed in [&present, &new] {
                requested.dependencies.push(PackageDependency {
                    mod_id: needed.key.mod_id.clone(),
                    requirement: VersionReq::STAR,
                    optional: false,
                    url: None,
                });
            }
            library.import_package(requested.clone()).unwrap();

            add_missing_dependencies(&mut library, profile, &requested.key.mod_id).unwrap();

            let mods = library.profiles[0].mods.iter();
            let mods: Vec<_> = mods
                .map(|selection| (selection.package.mod_id.as_str(), selection.enabled))
                .collect();
            assert_eq!(
                mods,
                [
                    ("author.present", false),
                    ("author.requested", enabled),
                    ("author.new", enabled),
                ]
            );
        }
    }
}
