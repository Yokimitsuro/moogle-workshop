use moogle_domain::{EditionId, GameId, ModId, ProfileId};
use semver::Version;
use std::path::PathBuf;

use crate::error::LibraryError;
use crate::library::ModLibrary;
use crate::package::{PackageKey, PackageOption, PackageRecord, PackageVariant};
use crate::profile::MoveDirection;

fn package_path(name: &str) -> PathBuf {
    if cfg!(windows) {
        PathBuf::from(format!(r"C:\mods\{name}.khmod"))
    } else {
        PathBuf::from(format!("/mods/{name}.khmod"))
    }
}

fn edition(value: &str) -> EditionId {
    EditionId::new(value).expect("valid edition")
}

#[test]
fn game_profiles_reject_another_game_in_the_same_edition() {
    let mut library = ModLibrary::default();
    let kh1 = GameId::new("kh1-final-mix").expect("game");
    let kh2 = GameId::new("kh2-final-mix").expect("game");
    let mut record = package("audio.kh1", Version::new(1, 0, 0), "pc-hd-1.5-2.5");
    record.variants[0].games = vec![kh1.clone()];
    let key = record.key.clone();
    let variant = record.variants[0].id.clone();
    library.import_package(record).expect("import");
    let wrong = library
        .create_game_profile("KH2", edition("pc-hd-1.5-2.5"), kh2)
        .expect("profile");
    assert!(matches!(
        library.assign_mod(wrong, key.clone(), &variant, 0),
        Err(LibraryError::IncompatibleGame { .. })
    ));
    let right = library
        .create_game_profile("KH1", edition("pc-hd-1.5-2.5"), kh1)
        .expect("profile");
    library
        .assign_mod(right, key, variant, 0)
        .expect("matching game");
    library.validate().expect("valid scoped library");
    // Loaded state is checked too, not just the UI/assignment command.
    library
        .profiles
        .iter_mut()
        .find(|profile| profile.id == right)
        .expect("profile")
        .game = Some(GameId::new("kh2-final-mix").expect("game"));
    assert!(matches!(
        library.validate(),
        Err(LibraryError::IncompatibleGame { .. })
    ));
}

fn package(mod_id: &str, version: Version, supported_edition: &str) -> PackageRecord {
    PackageRecord {
        key: PackageKey {
            mod_id: ModId::new(mod_id).expect("valid mod id"),
            version,
        },
        path: package_path(mod_id),
        name: format!("Test {mod_id}"),
        authors: vec!["Tester".to_owned()],
        dependencies: Vec::new(),
        conflicts: Vec::new(),
        variants: vec![PackageVariant {
            id: "default".to_owned(),
            games: vec![GameId::new("kh.test").expect("valid game")],
            editions: vec![edition(supported_edition)],
            operation_count: 1,
            options: Vec::new(),
        }],
    }
}

#[test]
fn importing_the_same_release_updates_in_place() {
    let mut library = ModLibrary::default();
    let mut record = package("author.mod", Version::new(1, 0, 0), "kh.collection");
    library
        .import_package(record.clone())
        .expect("valid package");
    record.name = "Updated title".to_owned();
    library.import_package(record).expect("valid replacement");

    assert_eq!(library.packages.len(), 1);
    assert_eq!(library.packages[0].name, "Updated title");
    library.validate().expect("valid library");
}

#[test]
fn rename_and_delete_only_change_profile_metadata() {
    let mut library = ModLibrary::default();
    let record = package("author.mod", Version::new(1, 0, 0), "kh.collection");
    let key = record.key.clone();
    library.import_package(record).unwrap();
    let first = library
        .create_profile("Original", edition("kh.collection"))
        .unwrap();
    library.assign_mod(first, key, "default", 0).unwrap();
    let second = library
        .create_profile("Second", edition("kh.collection"))
        .unwrap();
    library.rename_profile(first, "  Mi perfil  ").unwrap();
    assert_eq!(library.profile(first).unwrap().name, "Mi perfil");
    assert_eq!(library.profile(first).unwrap().mods.len(), 1);
    assert_eq!(library.active_profile, Some(second));
    assert!(library.rename_profile(first, " ").is_err());
    assert!(library.rename_profile(first, "é".repeat(129)).is_err());
    assert_eq!(library.profile(first).unwrap().name, "Mi perfil");
    library.delete_profile(first).unwrap();
    assert_eq!(library.packages.len(), 1);
    assert_eq!(library.active_profile, Some(second));
    library.delete_profile(second).unwrap();
    assert_eq!(library.active_profile, None);
    assert_eq!(library.packages.len(), 1);
    assert!(library.delete_profile(first).is_err());
    library.validate().unwrap();
}

#[test]
fn profiles_activate_assign_and_order_mods_deterministically() {
    let target_edition = edition("kh.collection");
    let first = package("z.mod", Version::new(1, 0, 0), target_edition.as_str());
    let second = package("a.mod", Version::new(2, 0, 0), target_edition.as_str());
    let first_key = first.key.clone();
    let second_key = second.key.clone();
    let mut library = ModLibrary::default();
    library.import_package(first).expect("valid first package");
    library
        .import_package(second)
        .expect("valid second package");
    let profile = library
        .create_profile("Mi perfil", target_edition)
        .expect("valid profile");

    library
        .assign_mod(profile, first_key, "default", 20)
        .expect("assign first");
    library
        .assign_mod(profile, second_key, "default", 10)
        .expect("assign second");
    library
        .set_mod_enabled(profile, &ModId::new("a.mod").expect("valid id"), true)
        .expect("enable mod");

    assert_eq!(library.active_profile, Some(profile));
    assert_eq!(library.profiles[0].mods[0].package.mod_id.as_str(), "a.mod");
    assert!(library.profiles[0].mods[0].enabled);
    library.validate().expect("valid library");
}

#[test]
fn optional_groups_are_selected_independently_per_profile() {
    let target_edition = edition("kh.collection");
    let mut record = package(
        "options.mod",
        Version::new(1, 0, 0),
        target_edition.as_str(),
    );
    record.variants[0].options.push(PackageOption {
        id: "extra-audio".to_owned(),
        name: "Extra audio".to_owned(),
        operation_count: 2,
    });
    record.variants[0].operation_count += 2;
    let key = record.key.clone();
    let mod_id = key.mod_id.clone();
    let mut library = ModLibrary::default();
    library.import_package(record).unwrap();
    let first = library
        .create_profile("First", target_edition.clone())
        .unwrap();
    let second = library.create_profile("Second", target_edition).unwrap();
    library
        .assign_mod(first, key.clone(), "default", 0)
        .unwrap();
    library.assign_mod(second, key, "default", 0).unwrap();

    library
        .set_mod_option_enabled(first, &mod_id, "extra-audio", true)
        .unwrap();
    assert!(
        library.profiles[0].mods[0]
            .enabled_options
            .contains("extra-audio")
    );
    assert!(library.profiles[1].mods[0].enabled_options.is_empty());
    assert!(matches!(
        library.set_mod_option_enabled(first, &mod_id, "missing", true),
        Err(LibraryError::UnknownOption { .. })
    ));
    library.validate().unwrap();
}

#[test]
fn priority_changes_restore_sorted_precedence() {
    let target_edition = edition("kh.collection");
    let first = package("first.mod", Version::new(1, 0, 0), target_edition.as_str());
    let second = package("second.mod", Version::new(1, 0, 0), target_edition.as_str());
    let first_key = first.key.clone();
    let second_key = second.key.clone();
    let mut library = ModLibrary::default();
    library.import_package(first).expect("valid first package");
    library
        .import_package(second)
        .expect("valid second package");
    let profile = library
        .create_profile("Orden", target_edition)
        .expect("valid profile");
    library
        .assign_mod(profile, first_key, "default", 0)
        .expect("assign first");
    library
        .assign_mod(profile, second_key, "default", 1)
        .expect("assign second");

    library
        .set_mod_priority(profile, &ModId::new("second.mod").expect("valid id"), -1)
        .expect("change priority");

    assert_eq!(
        library.profiles[0].mods[0].package.mod_id.as_str(),
        "second.mod"
    );
}

#[test]
fn assignment_rejects_unknown_or_incompatible_variants() {
    let mut library = ModLibrary::default();
    let record = package("author.mod", Version::new(1, 0, 0), "kh.one");
    let key = record.key.clone();
    library.import_package(record).expect("valid package");
    let profile = library
        .create_profile("KH distinto", edition("kh.three"))
        .expect("valid profile");

    assert!(matches!(
        library.assign_mod(profile, key.clone(), "missing", 0),
        Err(LibraryError::UnknownVariant { .. })
    ));
    assert!(matches!(
        library.assign_mod(profile, key, "default", 0),
        Err(LibraryError::IncompatibleVariant { .. })
    ));
}

#[test]
fn validation_rejects_relative_paths_and_dangling_active_profiles() {
    let mut invalid_package = package("author.mod", Version::new(1, 0, 0), "kh.one");
    invalid_package.path = PathBuf::from("relative.khmod");
    assert!(matches!(
        ModLibrary::default().import_package(invalid_package),
        Err(LibraryError::InvalidPackagePath(_))
    ));

    let library = ModLibrary {
        active_profile: Some(ProfileId::new()),
        ..ModLibrary::default()
    };
    assert!(matches!(
        library.validate(),
        Err(LibraryError::UnknownProfile(_))
    ));
}

#[test]
fn reimport_is_atomic_when_a_selected_variant_would_disappear() {
    let target_edition = edition("kh.collection");
    let record = package("author.mod", Version::new(1, 0, 0), target_edition.as_str());
    let key = record.key.clone();
    let mut library = ModLibrary::default();
    library
        .import_package(record.clone())
        .expect("valid package");
    let profile = library
        .create_profile("Activo", target_edition)
        .expect("valid profile");
    library
        .assign_mod(profile, key, "default", 0)
        .expect("valid selection");

    let mut incompatible_update = record;
    incompatible_update.variants[0].id = "replacement".to_owned();
    assert!(matches!(
        library.import_package(incompatible_update),
        Err(LibraryError::UnknownVariant { .. })
    ));
    assert_eq!(library.packages[0].variants[0].id, "default");
    library.validate().expect("original state remains valid");
}

#[test]
fn removing_a_package_is_blocked_while_a_profile_uses_it() {
    let target_edition = edition("kh.collection");
    let record = package("author.mod", Version::new(1, 0, 0), target_edition.as_str());
    let key = record.key.clone();
    let mut library = ModLibrary::default();
    library.import_package(record).expect("valid package");
    let profile = library
        .create_profile("Activo", target_edition)
        .expect("valid profile");
    library
        .assign_mod(profile, key.clone(), "default", 0)
        .expect("valid selection");

    assert!(matches!(
        library.remove_package(&key),
        Err(LibraryError::PackageInUse(_, _))
    ));
    assert_eq!(library.packages.len(), 1);
}

#[test]
fn a_shared_mod_can_be_removed_from_one_profile_without_affecting_the_other() {
    let mut library = ModLibrary::default();
    let record = package("shared.mod", Version::new(1, 0, 0), "kh.collection");
    let key = record.key.clone();
    library.import_package(record).unwrap();
    let first = library
        .create_profile("First", edition("kh.collection"))
        .unwrap();
    let second = library
        .create_profile("Second", edition("kh.collection"))
        .unwrap();
    library.append_mod(first, key.clone(), "default").unwrap();
    library.append_mod(second, key.clone(), "default").unwrap();
    library.set_mod_enabled(second, &key.mod_id, true).unwrap();
    assert!(matches!(
        library.append_mod(first, key.clone(), "default"),
        Err(LibraryError::ModAlreadyAssigned(_))
    ));
    library.unassign_mod(first, &key.mod_id).unwrap();
    assert!(library.profile(first).unwrap().mods.is_empty());
    assert_eq!(library.profile(second).unwrap().mods.len(), 1);
    assert!(library.profile(second).unwrap().mods[0].enabled);
    assert_eq!(library.packages.len(), 1);
    assert!(matches!(
        library.unassign_mod(first, &key.mod_id),
        Err(LibraryError::ModNotAssigned(_))
    ));
    library.append_mod(first, key, "default").unwrap();
    library.validate().unwrap();
}

#[test]
fn explicit_package_removal_detaches_only_the_exact_release_and_preserves_order() {
    let mut library = ModLibrary::default();
    let old = package("shared.mod", Version::new(1, 0, 0), "kh.collection");
    let old_key = old.key.clone();
    let mut newer = package("shared.mod", Version::new(2, 0, 0), "kh.collection");
    newer.path = package_path("shared-mod-v2");
    let newer_key = newer.key.clone();
    let other = package("other.mod", Version::new(1, 0, 0), "kh.collection");
    let other_key = other.key.clone();
    for record in [old, newer, other] {
        library.import_package(record).unwrap();
    }
    let first = library
        .create_profile("First", edition("kh.collection"))
        .unwrap();
    let second = library
        .create_profile("Second", edition("kh.collection"))
        .unwrap();
    let third = library
        .create_profile("New version", edition("kh.collection"))
        .unwrap();
    library
        .append_mod(first, old_key.clone(), "default")
        .unwrap();
    library
        .append_mod(first, other_key.clone(), "default")
        .unwrap();
    library
        .append_mod(second, old_key.clone(), "default")
        .unwrap();
    library
        .append_mod(third, newer_key.clone(), "default")
        .unwrap();
    library
        .set_mod_enabled(first, &other_key.mod_id, true)
        .unwrap();
    library.remove_package_with_selections(&old_key).unwrap();
    let remaining = &library.profile(first).unwrap().mods;
    assert_eq!(remaining.len(), 1);
    assert_eq!(remaining[0].package, other_key);
    assert_eq!(remaining[0].priority, 0);
    assert!(remaining[0].enabled);
    assert!(library.profile(second).unwrap().mods.is_empty());
    assert_eq!(library.profile(third).unwrap().mods[0].package, newer_key);
    assert_eq!(library.packages.len(), 2);
    assert_eq!(library.active_profile, Some(third));
    assert!(library.remove_package_with_selections(&old_key).is_err());
    assert_eq!(library.packages.len(), 2);
    library.validate().unwrap();
}

#[test]
fn moving_mods_normalizes_priorities_and_stops_at_boundaries() {
    let target_edition = edition("kh.collection");
    let first = package("first.mod", Version::new(1, 0, 0), target_edition.as_str());
    let second = package("second.mod", Version::new(1, 0, 0), target_edition.as_str());
    let first_key = first.key.clone();
    let second_key = second.key.clone();
    let mut library = ModLibrary::default();
    library.import_package(first).expect("valid first package");
    library
        .import_package(second)
        .expect("valid second package");
    let profile = library
        .create_profile("Orden", target_edition)
        .expect("valid profile");
    library
        .assign_mod(profile, first_key, "default", -100)
        .expect("assign first");
    library
        .assign_mod(profile, second_key, "default", 100)
        .expect("assign second");

    assert!(
        library
            .move_mod(
                profile,
                &ModId::new("second.mod").expect("valid id"),
                MoveDirection::Earlier,
            )
            .expect("move second")
    );
    assert_eq!(
        library.profiles[0]
            .mods
            .iter()
            .map(|selection| (selection.package.mod_id.as_str(), selection.priority))
            .collect::<Vec<_>>(),
        [("second.mod", 0), ("first.mod", 1)]
    );
    assert!(
        !library
            .move_mod(
                profile,
                &ModId::new("second.mod").expect("valid id"),
                MoveDirection::Earlier,
            )
            .expect("boundary is a no-op")
    );
    assert!(
        library
            .move_mod(
                profile,
                &ModId::new("second.mod").expect("valid id"),
                MoveDirection::Later,
            )
            .expect("move second back")
    );
    assert_eq!(
        library.profiles[0]
            .mods
            .iter()
            .map(|selection| (selection.package.mod_id.as_str(), selection.priority))
            .collect::<Vec<_>>(),
        [("first.mod", 0), ("second.mod", 1)]
    );
    assert!(
        !library
            .move_mod(
                profile,
                &ModId::new("second.mod").expect("valid id"),
                MoveDirection::Later,
            )
            .expect("last boundary is a no-op")
    );
}

#[test]
fn new_mods_append_below_existing_mods_without_overflow() {
    let target_edition = edition("kh.collection");
    let mut library = ModLibrary::default();
    let profile = library
        .create_profile("Order", target_edition.clone())
        .unwrap();
    for id in ["z.mod", "a.mod", "b.mod"] {
        let record = package(id, Version::new(1, 0, 0), target_edition.as_str());
        let key = record.key.clone();
        library.import_package(record).unwrap();
        library.append_mod(profile, key, "default").unwrap();
        if id == "z.mod" {
            library
                .set_mod_priority(profile, &ModId::new(id).unwrap(), i32::MAX)
                .unwrap();
        }
    }
    assert_eq!(
        library.profiles[0]
            .mods
            .iter()
            .map(|item| item.package.mod_id.as_str())
            .collect::<Vec<_>>(),
        ["z.mod", "a.mod", "b.mod"]
    );
    assert_eq!(
        library.profiles[0]
            .mods
            .iter()
            .map(|item| item.priority)
            .collect::<Vec<_>>(),
        [0, 1, 2]
    );
    assert!(library.profiles[0].mods.iter().all(|item| !item.enabled));
}

#[test]
fn endpoint_moves_preserve_other_mods_and_enabled_flags() {
    let target_edition = edition("kh.collection");
    let mut library = ModLibrary::default();
    let profile = library
        .create_profile("Order", target_edition.clone())
        .unwrap();
    for (index, id) in ["a.mod", "b.mod", "c.mod", "d.mod"].iter().enumerate() {
        let record = package(id, Version::new(1, 0, 0), target_edition.as_str());
        let key = record.key.clone();
        library.import_package(record).unwrap();
        library
            .assign_mod(profile, key, "default", index as i32 * 10 - 20)
            .unwrap();
    }
    let first = ModId::new("a.mod").unwrap();
    let last = ModId::new("d.mod").unwrap();
    library.set_mod_enabled(profile, &first, false).unwrap();
    assert!(
        library
            .move_mod(profile, &last, MoveDirection::First)
            .unwrap()
    );
    assert_eq!(
        library.profiles[0]
            .mods
            .iter()
            .map(|selection| selection.package.mod_id.as_str())
            .collect::<Vec<_>>(),
        ["d.mod", "a.mod", "b.mod", "c.mod"]
    );
    assert!(
        !library
            .move_mod(profile, &last, MoveDirection::First)
            .unwrap()
    );
    assert!(
        library
            .move_mod(profile, &first, MoveDirection::Last)
            .unwrap()
    );
    assert_eq!(
        library.profiles[0]
            .mods
            .iter()
            .map(|selection| selection.package.mod_id.as_str())
            .collect::<Vec<_>>(),
        ["d.mod", "b.mod", "c.mod", "a.mod"]
    );
    assert!(
        !library
            .move_mod(profile, &first, MoveDirection::Last)
            .unwrap()
    );
    assert_eq!(
        library.profiles[0]
            .mods
            .iter()
            .map(|selection| selection.priority)
            .collect::<Vec<_>>(),
        [0, 1, 2, 3]
    );
    assert!(!library.profiles[0].mods[3].enabled);
    assert!(
        library.profiles[0]
            .mods
            .iter()
            .all(|selection| selection.variant_id == "default")
    );
}

#[test]
fn a_profile_can_choose_its_game_folder() {
    let mut library = ModLibrary::default();
    let profile = library
        .create_profile("Critical Mix", edition("pc-hd-1.5-2.5"))
        .expect("profile");
    let folder = package_path("game").with_extension("");
    library
        .set_profile_installation(profile, Some(folder.clone()))
        .expect("absolute folder");
    library.validate().expect("valid library");
    assert_eq!(library.profiles[0].installation, Some(folder));

    let relative = library.set_profile_installation(profile, Some(PathBuf::from("game")));
    assert!(matches!(
        relative,
        Err(LibraryError::InvalidInstallation(_))
    ));
    library
        .set_profile_installation(profile, None)
        .expect("usual folder");
    assert_eq!(library.profiles[0].installation, None);
}

#[test]
fn a_profile_remembers_which_mods_of_the_folder_it_uses() {
    let mut library = ModLibrary::default();
    let profile = library
        .create_profile("Days", EditionId::new("pc-days-port").unwrap())
        .unwrap();
    for (folder, enabled) in [("HD PACK", false), ("Cloud", false), ("Cloud", true)] {
        library
            .set_folder_mod_enabled(profile, folder.into(), enabled)
            .unwrap();
    }
    for bad in ["", "a\nb", "a/b", "..\\b"] {
        let result = library.set_folder_mod_enabled(profile, bad.into(), true);
        assert!(result.is_err(), "{bad}");
    }
    let choices = &library.profiles[0].folder_mods;
    let choices = choices.iter().map(|(name, on)| (name.as_str(), *on));
    assert!(choices.eq([("Cloud", true), ("HD PACK", false)]));
    library.validate().unwrap();
}
