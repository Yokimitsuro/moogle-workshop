//! Mods that need other mods.

use super::fixture::Repository;
use crate::error::ImportError;
use crate::manifest;
use crate::review::{RepositoryDependencyReview, review_dependencies};

#[test]
fn legacy_dependencies_become_verified_game_scoped_constraints() {
    let repository = Repository::new("title: Dependant fixture\ngame: kh2\ndependencies:\n- name: Example/Shared-Assets.git\nassets:\n- name: remastered/example.bin\n  method: copy\n  source:\n  - name: source.bin\n")
        .file("source.bin", "synthetic");

    let package = repository.package(None);
    let dependency = &package.manifest().dependencies[0];
    assert_eq!(
        dependency.id.as_str(),
        "external.github.com.example.shared-assets.kh2-final-mix"
    );
    assert_eq!(dependency.requirement.to_string(), "*");
    assert!(!dependency.optional);
}

#[test]
fn dependency_review_uses_normalized_exact_github_urls() {
    let manifest = manifest::parse(
        b"title: Dependency review\ngame: kh2\ndependencies:\n- name: Owner/Shared.git\nassets:\n- name: example.bin\n  method: copy\n  source:\n  - name: source.bin\n",
    )
    .unwrap();
    assert_eq!(
        review_dependencies(manifest.dependencies.as_deref().unwrap()),
        vec![RepositoryDependencyReview {
            name: "owner/shared".into(),
            url: "https://github.com/owner/shared".into(),
            is_installed: false,
        }]
    );
}

#[test]
fn legacy_dependencies_reject_ambiguous_invalid_and_self_references() {
    for yaml in [
        "title: Invalid\ngame: kh2\ndependencies: dependency\nassets: []\n",
        "title: Invalid\ngame: kh2\ndependencies:\n- name: owner/repository\n  optional: true\nassets: []\n",
        "title: Invalid\ngame: kh2\ndependencies:\n- name: owner/repository\n- name: OWNER/REPOSITORY.git\nassets: []\n",
        "title: Invalid\ngame: kh2\ndependencies:\n- name: owner/../repository\nassets: []\n",
    ] {
        assert!(manifest::parse(yaml.as_bytes()).is_err(), "accepted {yaml}");
    }

    let repository = Repository::new("title: Self reference\ngame: kh2\ndependencies:\n- name: Team/Main\nassets:\n- name: remastered/example.bin\n  method: copy\n  source:\n  - name: source.bin\n")
        .file("source.bin", "synthetic")
        .published_at("https://github.com/team/main.git");
    let result = repository.import(None);
    assert!(matches!(result, Err(ImportError::Manifest(_))));
    assert!(repository.has_no_packages());
}
