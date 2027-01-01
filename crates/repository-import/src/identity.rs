//! The identifiers of the packages made from repositories.

use moogle_source_download::repository_name;
use std::collections::BTreeSet;
use url::Url;

use crate::error::ImportError;
use crate::manifest::{LegacyDependency, normalize_dependency_name};
use crate::package::PackageDependency;

/// The mods that come as a file use this address, which does not exist.
pub(crate) const ARCHIVE_HOST: &str = "archive.moogle.invalid";

pub(crate) fn repository_id(url: &Url) -> String {
    let host = url.host_str().unwrap_or("git").to_ascii_lowercase();
    let path = url
        .path()
        .trim_matches('/')
        .trim_end_matches(".git")
        .to_ascii_lowercase();
    let raw = format!("external.{host}.{}", path.replace('/', "."));
    let clean = raw
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || matches!(character, '-' | '_' | '.') {
                character
            } else {
                '-'
            }
        })
        .collect::<String>();
    clean.chars().take(128).collect()
}

/// Every mod imported from `url` has this identifier, a dot and its game.
pub fn package_id_prefix(url: &Url) -> String {
    repository_id(url).chars().take(88).collect()
}

pub(crate) fn scoped_repository_id(url: &Url, game: &str) -> String {
    // The game is part of the name, because a mod without one can be imported for several.
    format!("{}.{game}", package_id_prefix(url))
}

/// The identifier of the mod of a repository of GitHub. Its name is in small letters.
fn github_id(name: &str, game: &str) -> String {
    let repository = format!("external.github.com.{}", name.replace('/', "."));
    let repository = repository.chars().take(88).collect::<String>();
    format!("{repository}.{game}")
}

/// A mod of GitHub that another one needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NeededMod {
    /// The owner and the repository, with a slash.
    pub name: String,
    pub id: String,
    pub url: String,
}

impl NeededMod {
    /// `text` is the address of its page, or only its name.
    #[must_use]
    pub fn find(text: &str, game: &str) -> Option<Self> {
        let text = text.trim();
        let name = repository_name(text).unwrap_or_else(|| text.to_owned());
        let id = github_id(&normalize_dependency_name(&name).ok()?, game);
        Some(Self {
            url: format!("https://github.com/{name}"),
            name,
            id,
        })
    }
}

pub(crate) fn translate_dependencies(
    dependencies: &[LegacyDependency],
    game: &str,
    package_id: &str,
) -> Result<Vec<PackageDependency>, ImportError> {
    let mut ids = BTreeSet::new();
    dependencies
        .iter()
        .map(|dependency| {
            let id = match dependency.url.map(Url::parse) {
                Some(Ok(url)) => scoped_repository_id(&url, game),
                _ => github_id(&normalize_dependency_name(&dependency.name)?, game),
            };
            if id == package_id {
                return Err(ImportError::Manifest(
                    "A package cannot depend on itself.".into(),
                ));
            }
            if !ids.insert(id.clone()) {
                return Err(ImportError::Manifest(
                    "Dependency identities must remain unique after normalization.".into(),
                ));
            }
            Ok(PackageDependency {
                id,
                requirement: "*",
                optional: dependency.is_optional,
            })
        })
        .collect()
}
