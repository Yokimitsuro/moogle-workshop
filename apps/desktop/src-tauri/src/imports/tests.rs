use moogle_library::{ModLibrary, PackageDependency, PackageOption, PackageRecord};
use moogle_profile_planner::package_record;
use moogle_profile_resolver::ProfileResolver;
use moogle_repository_import::{
    DetachedRepository, RepositoryDependencyReview, RepositoryOption, RepositoryReview,
};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use std::time::{Duration, SystemTime};

use super::dependencies::{copies_of, import_repository_graph_with};
use super::jobs::{CANCELLED, begin_commit, request_cancellation};
use super::messages::InstalledMod;
use super::operations::{mark_installed, mark_used};
use super::publish::{Choices, Purpose, add_to_library, needed_first, stage_local_package};
use super::staging::{
    LEFTOVER_AGE, cleanup_stale_staging_root, is_download_name, is_owned_install_staging_name,
    is_owned_staging_name, remove_downloads, remove_unfinished_copies,
};
use crate::library::store::open_local_package;
use crate::profiles::fixture;
use crate::system::host::display_path;

#[test]
fn stale_staging_cleanup_is_scoped_to_owned_old_directories() {
    let root = tempfile::tempdir().unwrap();
    let old = root.path().join("job-Ab12cd");
    let unrelated = root.path().join("repository-cache");
    fs::create_dir_all(&old).unwrap();
    fs::create_dir_all(&unrelated).unwrap();
    fs::write(old.join("payload.bin"), b"old").unwrap();

    let next_start = SystemTime::now() + LEFTOVER_AGE + Duration::from_secs(1);

    assert_eq!(
        cleanup_stale_staging_root(root.path(), next_start, LEFTOVER_AGE, is_owned_staging_name)
            .unwrap(),
        1
    );
    assert!(!old.exists());
    assert!(unrelated.exists());
}

#[test]
fn stale_staging_cleanup_preserves_recent_jobs() {
    let root = tempfile::tempdir().unwrap();
    let recent = root.path().join("job-Ef34gh");
    fs::create_dir_all(&recent).unwrap();
    fs::write(recent.join("payload.bin"), b"recent").unwrap();

    assert_eq!(
        cleanup_stale_staging_root(
            root.path(),
            SystemTime::now(),
            LEFTOVER_AGE,
            is_owned_staging_name
        )
        .unwrap(),
        0
    );
    assert!(recent.exists());
}

#[test]
fn an_interrupted_preparation_does_not_keep_its_work_folder_forever() {
    let root = tempfile::tempdir().unwrap();
    let interrupted = root.path().join("moogle-kh2-final-mix-stage-OAWWdc");
    let runtime_cache = root.path().join("runtime-cache");
    fs::create_dir_all(&interrupted).unwrap();
    fs::create_dir_all(&runtime_cache).unwrap();
    fs::write(interrupted.join("5.pkg"), b"rebuilt package").unwrap();
    let clean = |now| {
        cleanup_stale_staging_root(
            root.path(),
            now,
            LEFTOVER_AGE,
            is_owned_install_staging_name,
        )
        .unwrap()
    };

    assert_eq!(clean(SystemTime::now()), 0);
    assert!(interrupted.exists());
    assert_eq!(
        clean(SystemTime::now() + LEFTOVER_AGE + Duration::from_secs(1)),
        1
    );
    assert!(!interrupted.exists());
    assert!(runtime_cache.exists());
    for name in [
        "moogle--stage-Ab12cd",
        "moogle-kh2-stage-short",
        "kh2-stage-Ab12cd",
    ] {
        assert!(!is_owned_install_staging_name(name), "accepted {name}");
    }
}

#[test]
fn a_mod_that_was_being_copied_does_not_stay_in_the_folder() {
    let root = tempfile::tempdir().unwrap();
    for name in [".tmpAb12cd", "a mod.khmod", ".tmp-notes.txt"] {
        fs::write(root.path().join(name), b"gigabytes").unwrap();
    }
    fs::create_dir(root.path().join(".tmpEf34gh")).unwrap();
    // This one is of the application that has just started.
    assert_eq!(remove_unfinished_copies(root.path(), SystemTime::now()), 0);
    let next_start = SystemTime::now() + LEFTOVER_AGE + Duration::from_secs(1);
    assert_eq!(remove_unfinished_copies(root.path(), next_start), 1);
    assert!(!root.path().join(".tmpAb12cd").exists());
    assert_eq!(fs::read_dir(root.path()).unwrap().count(), 3);
}

#[test]
fn staging_cleanup_rejects_non_owned_names() {
    for name in [
        "job-short",
        "job-abcdefg",
        "job-abc_de",
        "other-Ab12cd",
        "JOB-Ab12cd",
    ] {
        assert!(!is_owned_staging_name(name), "accepted {name}");
    }
    assert!(is_owned_staging_name("job-Ab12cd"));
}

#[test]
fn the_downloads_that_were_not_finished_can_be_forgotten() {
    let root = tempfile::tempdir().unwrap();
    let download = root.path().join("download-0123456789abcdef");
    let job = root.path().join("job-Ab12cd");
    fs::create_dir_all(download.join("files")).unwrap();
    fs::create_dir_all(&job).unwrap();
    assert_eq!(remove_downloads(root.path()).unwrap(), 1);
    assert!(!download.exists() && job.exists());
    for name in ["download-", "download-0123", "download-0123456789abcdeg"] {
        assert!(!is_download_name(name), "accepted {name}");
    }
}

fn write_repository(root: &Path, dependencies: &[&str]) {
    fs::create_dir_all(root).unwrap();
    fs::write(root.join("source.bin"), b"fixture").unwrap();
    let dependencies = if dependencies.is_empty() {
        String::new()
    } else {
        format!(
            "dependencies:\n{}",
            dependencies
                .iter()
                .map(|name| format!("- name: {name}\n"))
                .collect::<String>()
        )
    };
    fs::write(
        root.join("mod.yml"),
        format!(
            "title: Dependency fixture\ngame: kh2\n{dependencies}assets:\n- name: remastered/example.bin\n  method: copy\n  source:\n  - name: source.bin\n"
        ),
    )
    .unwrap();
}

fn detached_repository(checkout: &Path, name: &str, dependencies: &[&str]) -> DetachedRepository {
    DetachedRepository {
        checkout: checkout.to_owned(),
        url: format!("https://github.com/{name}"),
        commit: "0123456789abcdef0123456789abcdef01234567".into(),
        release: None,
        review: RepositoryReview {
            download_size: 0,
            options: Vec::new(),
            token: name.replace('/', "-"),
            title: "Dependency fixture".into(),
            author: None,
            description: None,
            icon: None,
            previews: Vec::new(),
            declared_game: Some("kh2".into()),
            detected_game: Some("kh2-final-mix".into()),
            other_games: Vec::new(),
            is_collection: false,
            supported_games: Vec::new(),
            importable_games: Vec::new(),
            disabled_optional_assets: 0,
            commit: "0123456789abcdef0123456789abcdef01234567".into(),
            warnings: Vec::new(),
            dependencies: dependencies
                .iter()
                .map(|dependency| RepositoryDependencyReview {
                    name: (*dependency).into(),
                    url: format!("https://github.com/{dependency}"),
                    is_installed: false,
                })
                .collect(),
            can_import: true,
            seed: None,
            scripts: Vec::new(),
            scripts_truncated: false,
            files: vec!["remastered/example.bin".into()],
        },
    }
}

fn verify_fixture(path: String) -> Result<PackageRecord, String> {
    let (_, package) = open_local_package(path)?;
    package.verify_all().map_err(|error| error.to_string())?;
    Ok(package_record(&package))
}

#[test]
fn local_packages_are_verified_from_a_copy_independent_of_the_original() {
    let temp = tempfile::tempdir().unwrap();
    let checkout = temp.path().join("checkout");
    write_repository(&checkout, &[]);
    let original = detached_repository(&checkout, "owner/local", &[])
        .finish(&temp.path().join("downloads"), None, &|_, _, _| {})
        .unwrap()
        .package_path;
    let bytes = fs::read(&original).unwrap();
    let staging = temp.path().join("staging");
    fs::create_dir(&staging).unwrap();

    let artifact =
        stage_local_package(&original, &staging, &|_, _, _| {}, &verify_fixture).unwrap();

    assert_eq!(fs::read(&original).unwrap(), bytes);
    fs::remove_file(&original).unwrap();
    assert!(artifact.path.starts_with(&staging));
    assert_eq!(fs::read(&artifact.path).unwrap(), bytes);
    assert_eq!(artifact.size, bytes.len() as u64);
    assert_eq!(artifact.sha256, format!("{:x}", Sha256::digest(&bytes)));
    let record = artifact.record.unwrap();
    assert_eq!(record.path, artifact.path.canonicalize().unwrap());
    verify_fixture(display_path(&record.path)).unwrap();
}

#[test]
fn damaged_local_packages_are_rejected_before_they_are_copied() {
    let temp = tempfile::tempdir().unwrap();
    let original = temp.path().join("broken.khmod");
    fs::write(&original, b"not a package").unwrap();
    let staging = temp.path().join("staging");
    fs::create_dir(&staging).unwrap();
    assert!(stage_local_package(&original, &staging, &|_, _, _| {}, &verify_fixture).is_err());
    assert_eq!(fs::read_dir(&staging).unwrap().count(), 0);
}

#[test]
fn accepted_cancellation_prevents_publication() {
    let state = AtomicU8::new(0);
    assert!(request_cancellation(&state));
    assert!(request_cancellation(&state)); // idempotent while cleaning up
    assert_eq!(begin_commit(&state), Err(CANCELLED.into()));
}

#[test]
fn publication_is_not_reported_as_cancelled() {
    let state = AtomicU8::new(0);
    begin_commit(&state).unwrap();
    assert!(!request_cancellation(&state));
    assert_eq!(state.load(Ordering::Acquire), 2);
}

#[test]
fn cancellation_commit_race_has_exactly_one_winner() {
    for _ in 0..100 {
        let state = Arc::new(AtomicU8::new(0));
        let cancel_state = state.clone();
        let cancel = std::thread::spawn(move || request_cancellation(&cancel_state));
        let committed = begin_commit(&state).is_ok();
        let cancelled = cancel.join().unwrap();
        assert_ne!(committed, cancelled);
    }
}

#[test]
fn dependency_graph_is_verified_in_dependency_first_order_without_network() {
    let temp = tempfile::tempdir().unwrap();
    let root_checkout = temp.path().join("root");
    let child_checkout = temp.path().join("child");
    write_repository(&root_checkout, &["owner/child"]);
    write_repository(&child_checkout, &[]);
    let load = |url: &str, _: &Path| -> Result<DetachedRepository, String> {
        if url == "https://github.com/owner/child" {
            Ok(detached_repository(&child_checkout, "owner/child", &[]))
        } else {
            Err(format!("unexpected dependency URL: {url}"))
        }
    };
    let artifacts = import_repository_graph_with(
        detached_repository(&root_checkout, "owner/root", &["owner/child"]),
        &temp.path().join("staging"),
        None,
        &[],
        &|_, _, _| {},
        &verify_fixture,
        &load,
        "legacy-archive",
    )
    .unwrap();
    assert_eq!(artifacts.len(), 2);
    assert_eq!(artifacts[0].kind, "git-repository");
    assert_eq!(artifacts[1].kind, "legacy-archive");
    assert_eq!(
        artifacts[0].record.as_ref().unwrap().key.mod_id.as_str(),
        "external.github.com.owner.child.kh2-final-mix"
    );
    assert_eq!(
        artifacts[1].record.as_ref().unwrap().key.mod_id.as_str(),
        "external.github.com.owner.root.kh2-final-mix"
    );
}

#[test]
fn dependency_cycle_fails_before_any_artifact_can_be_published() {
    let temp = tempfile::tempdir().unwrap();
    let root_checkout = temp.path().join("root");
    let child_checkout = temp.path().join("child");
    write_repository(&root_checkout, &["owner/child"]);
    write_repository(&child_checkout, &["owner/root"]);
    let load = |url: &str, _: &Path| -> Result<DetachedRepository, String> {
        match url {
            "https://github.com/owner/child" => Ok(detached_repository(
                &child_checkout,
                "owner/child",
                &["owner/root"],
            )),
            _ => Err(format!("unexpected dependency URL: {url}")),
        }
    };
    let result = import_repository_graph_with(
        detached_repository(&root_checkout, "owner/root", &["owner/child"]),
        &temp.path().join("staging"),
        None,
        &[],
        &|_, _, _| {},
        &verify_fixture,
        &load,
        "git-repository",
    );
    let error = match result {
        Err(error) => error,
        Ok(_) => panic!("cyclic dependency graph was accepted"),
    };
    assert!(error.contains("dependency cycle"));
}

/// A version of a mod of a repository.
fn from_repository(name: &str, commit: &str, needs: &[&str]) -> PackageRecord {
    let mut record = fixture::record(name);
    record.key.version = format!("0.0.0+git.{commit}").parse().unwrap();
    record.path.set_file_name(format!("{name}-{commit}.khmod"));
    record.dependencies = needs
        .iter()
        .map(|needed| PackageDependency {
            mod_id: fixture::record(needed).key.mod_id,
            requirement: "*".parse().unwrap(),
            optional: false,
            url: None,
        })
        .collect();
    record
}

/// The mods of the first profile: name, commit and whether they are on.
fn mods_of_profile(library: &ModLibrary) -> Vec<(&str, &str, bool)> {
    let mods = library.profiles[0].mods.iter();
    mods.map(|selection| {
        let commit = selection.package.version.build.as_str();
        let id = selection.package.mod_id.as_str();
        (id, commit.trim_start_matches("git."), selection.enabled)
    })
    .collect()
}

#[test]
fn an_update_changes_the_mod_in_its_profiles_and_brings_what_it_needs() {
    let publish =
        |library, records, purpose| add_to_library(library, records, purpose, &|_| false).unwrap();
    let library = ModLibrary::default();
    let old = vec![from_repository("mod", "aaa", &[]), fixture::record("own")];
    let old_copies = [old[0].path.clone()];
    let library = publish(library, old, Purpose::Add(Choices::default())).library;
    assert_eq!(
        mods_of_profile(&library),
        [("mod", "aaa", true), ("own", "", true)]
    );

    let new = || {
        vec![
            from_repository("needed", "bbb", &[]),
            from_repository("mod", "ccc", &["needed"]),
        ]
    };
    for purpose in [Purpose::Update, Purpose::Add(Choices::default())] {
        let update = publish(library.clone(), new(), purpose);
        let mut mods = mods_of_profile(&update.library);
        mods.sort_unstable();
        assert_eq!(
            mods,
            [
                ("mod", "ccc", true),
                ("needed", "bbb", true),
                ("own", "", true),
            ]
        );
        assert_eq!(update.replaced, old_copies);
        assert_eq!(update.library.packages.len(), 3);
        assert_eq!(update.library.profiles.len(), 1);
    }
}

#[test]
fn an_update_does_not_put_a_mod_in_a_profile() {
    let mut library = ModLibrary::default();
    library
        .import_package(from_repository("mod", "aaa", &[]))
        .unwrap();
    let new = vec![from_repository("mod", "bbb", &[])];
    let update = add_to_library(library.clone(), new.clone(), Purpose::Update, &|_| false).unwrap();
    assert!(update.library.profiles.is_empty());
    assert_eq!(update.library.packages, new);

    // Adding it again does, like the first time.
    let added = add_to_library(library, new, Purpose::Add(Choices::default()), &|_| false).unwrap();
    assert_eq!(mods_of_profile(&added.library), [("mod", "bbb", true)]);
}

#[test]
fn a_file_with_another_version_does_not_replace_the_mod() {
    let old = fixture::record("mod");
    let mut new = old.clone();
    new.key.version = "2.0.0".parse().unwrap();
    let mut library = ModLibrary::default();
    for record in [old, new] {
        library = add_to_library(
            library,
            vec![record],
            Purpose::Add(Choices::default()),
            &|_| false,
        )
        .unwrap()
        .library;
    }
    assert_eq!(library.packages.len(), 2);
    assert_eq!(library.profiles[0].mods[0].package.version.major, 1);
}

#[test]
fn an_update_uses_the_packages_of_the_same_repository() {
    let installed = [
        ("external.github.com.author.voices.kh1-final-mix", "one"),
        ("external.github.com.author.voices.kh2-final-mix", "two"),
        (
            "external.github.com.author.voices-extra.kh1-final-mix",
            "other",
        ),
    ];
    let installed = installed.map(|(id, path)| InstalledMod {
        id: id.to_owned(),
        package: PathBuf::from(path),
        options: Vec::new(),
    });
    let copies = copies_of("https://github.com/Author/Voices.git", &installed);
    let copies: Vec<_> = copies.iter().map(|copy| copy.package.as_path()).collect();
    assert_eq!(copies, ["one", "two"].map(Path::new));
    assert!(copies_of("not an address", &installed).is_empty());
}

#[test]
fn the_chosen_options_are_on_from_the_start() {
    const URL: &str = "https://github.com/author/songs";
    let songs = |commit: &str, parts: &[&str]| {
        let mut record = from_repository("songs", commit, &[]);
        record.key.mod_id = "external.github.com.author.songs.kh1-final-mix"
            .parse()
            .unwrap();
        record.variants[0].options = parts
            .iter()
            .map(|part| PackageOption {
                id: (*part).into(),
                name: part.to_uppercase(),
                operation_count: 1,
                group: None,
            })
            .collect();
        record
    };
    let add = |library: ModLibrary, record: PackageRecord, options: &[(&str, bool)]| {
        let options: Vec<_> = options.iter().map(|(id, on)| ((*id).into(), *on)).collect();
        let choices = Choices {
            places: &["kh1-final-mix".to_owned()],
            options: &options,
        };
        let update = add_to_library(library, vec![record], Purpose::Add(choices), &|_| false);
        update.unwrap().library
    };
    let used = |library: &ModLibrary| {
        let mut options = ["opening", "ending"].map(|id| RepositoryOption {
            id: id.into(),
            name: id.to_uppercase(),
            size: 0,
            group: None,
            is_on: false,
        });
        mark_used(library, URL, &mut options);
        options.map(|option| option.is_on)
    };
    assert_eq!(used(&ModLibrary::default()), [false, false]);

    // The other song was not downloaded.
    let library = add(
        ModLibrary::default(),
        songs("aaa", &["opening"]),
        &[("opening", true), ("ending", false)],
    );
    assert_eq!(used(&library), [true, false]);

    // The mod is added again, now with the other song.
    let library = add(
        library,
        songs("bbb", &["ending"]),
        &[("opening", false), ("ending", true)],
    );
    assert_eq!(used(&library), [false, true]);
    assert_eq!(library.profiles[0].mods.len(), 1);
}

#[test]
fn a_mod_that_is_already_there_is_not_asked_again() {
    let temp = tempfile::tempdir().unwrap();
    let needs = ["author/shared", "author/shared-extra", "author/other"];
    let mut review = detached_repository(temp.path(), "author/main", &needs).review;
    let mut library = ModLibrary::default();
    // The last one is only installed for another game.
    for name in ["shared.kh2-final-mix", "other.kh1-final-mix"] {
        let id = format!("external.github.com.author.{name}");
        library
            .import_package(from_repository(&id, "aaa", &[]))
            .unwrap();
    }
    mark_installed(&library, &mut review);
    let installed: Vec<_> = review
        .dependencies
        .iter()
        .map(|it| it.is_installed)
        .collect();
    assert_eq!(installed, [true, false, false]);
}

#[test]
fn a_mod_is_not_added_before_the_ones_that_it_needs() {
    let mut wanted = fixture::record("mod");
    let needs = ["needed", "unknown", "elsewhere"];
    wanted.dependencies = from_repository("mod", "aaa", &needs).dependencies;
    wanted.dependencies[0].url = Some("https://github.com/Aqua/needed".into());
    wanted.dependencies[2].url = Some("https://example.com/a/elsewhere".into());
    let mut library = ModLibrary::default();
    let answer = |library: &ModLibrary, records: &[PackageRecord]| {
        let summary = needed_first(library, records)?;
        let needed = summary.needed.into_iter();
        Some(needed.map(|it| (it.name, it.url)).collect::<Vec<_>>())
    };
    // The others are not in GitHub, so they are not told.
    let expected = vec![(
        "Aqua/needed".to_owned(),
        "https://github.com/Aqua/needed".to_owned(),
    )];
    let alone = [wanted.clone()];
    assert_eq!(answer(&library, &alone), Some(expected));
    let together = [fixture::record("needed"), wanted.clone()];
    assert_eq!(answer(&library, &together), None);
    library.import_package(fixture::record("needed")).unwrap();
    assert_eq!(answer(&library, &alone), None);
    wanted.dependencies[0].optional = true;
    assert_eq!(answer(&ModLibrary::default(), &[wanted]), None);
}

#[test]
fn each_seed_has_its_own_profile_with_the_mods_in_their_order() {
    let seed = |name: &str| {
        let mut record = from_repository(name, "aaa", &["base", "companion"]);
        for needed in &mut record.dependencies {
            needed.optional = true;
        }
        record
    };
    let add = |library: ModLibrary, name: &str, profile: &str| {
        let needed = ["base", "companion"].map(|id| from_repository(id, "bbb", &[]));
        let records = needed.into_iter().chain([seed(name)]).collect();
        add_to_library(library, records, Purpose::Seed(profile), &|_| false).unwrap()
    };
    let mut library = ModLibrary::default();
    let own = vec![fixture::record("own")];
    library = add_to_library(library, own, Purpose::Add(Choices::default()), &|_| false)
        .unwrap()
        .library;

    let first = add(library, "first", "Ana");
    let second = add(first.library.clone(), "second", " Ana 2 ");
    let profiles = &second.library.profiles;
    let names: Vec<_> = profiles[1..].iter().map(|profile| &profile.name).collect();
    assert_eq!(names, ["Ana", "Ana 2"]);
    for (profile, seed) in profiles[1..].iter().zip(["first", "second"]) {
        let mods = profile.mods.iter();
        let mods: Vec<_> = mods
            .map(|used| (used.package.mod_id.as_str(), used.priority, used.enabled))
            .collect();
        assert_eq!(
            mods,
            [(seed, 0, true), ("companion", 1, true), ("base", 2, true)]
        );
        // The last one that is applied wins.
        let report = ProfileResolver::resolve(&second.library, profile.id).unwrap();
        let applied = report.ordered.iter();
        let applied: Vec<_> = applied.map(|used| used.package.mod_id.as_str()).collect();
        assert_eq!(applied, ["base", "companion", seed]);
        assert!(profile.own_saves);
    }
    // The profile of the other mods does not change.
    assert!(!profiles[0].own_saves);
    assert_eq!(profiles[0].mods.len(), 1);
    assert_eq!(second.library.active_profile, Some(profiles[2].id));
    let summary = second.summaries.last().unwrap();
    assert_eq!(summary.auto_profile_ids, [profiles[2].id.to_string()]);
    assert!(!summary.needs_profile);

    // The same seed again only says where it is.
    let again = add(second.library.clone(), "first", "Another name");
    assert_eq!(again.library.profiles, second.library.profiles);
    let summary = again.summaries.last().unwrap();
    assert_eq!(summary.auto_profile_ids, [profiles[1].id.to_string()]);
}
