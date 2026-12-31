//! Imports a repository and all the ones that it needs.

use moogle_library::PackageRecord;
use moogle_repository_import::{
    DetachedRepository, ImportError, PreparedRepository, RepositoryDependencyReview,
    RepositoryImport, inspect_new_version, package_id_prefix,
};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use tauri::Url;

use super::messages::{Artifact, InstalledMod};
use crate::system::host::display_path;

const MAX_DEPENDENCY_REPOSITORIES: usize = 64;
const MAX_DEPENDENCY_DEPTH: usize = 16;

type RepositoryLoader<'a> = dyn Fn(&str, &Path) -> Result<DetachedRepository, String> + 'a;

fn repository_key(url: &str) -> String {
    url.trim()
        .trim_end_matches('/')
        .trim_end_matches(".git")
        .to_ascii_lowercase()
}

struct DependencyGraph<'a> {
    staging: &'a Path,
    checkouts: &'a Path,
    artifacts: &'a Path,
    game: &'a str,
    installed: &'a [InstalledMod],
    progress: &'a dyn Fn(&str, u64, Option<u64>),
    verify: &'a dyn Fn(String) -> Result<PackageRecord, String>,
    load: &'a RepositoryLoader<'a>,
    visiting: BTreeSet<String>,
    completed: BTreeMap<String, String>,
    dependency_count: usize,
    output: Vec<Artifact>,
    root_kind: &'a str,
}

impl DependencyGraph<'_> {
    /// Imports a repository after the ones that it needs. The first one has depth 0.
    fn visit(
        &mut self,
        repository: DetachedRepository,
        expected_id: Option<&str>,
        depth: usize,
    ) -> Result<(), String> {
        if depth > MAX_DEPENDENCY_DEPTH {
            return Err(format!(
                "Repository dependency depth exceeds the safe limit of {MAX_DEPENDENCY_DEPTH}."
            ));
        }
        let key = repository_key(&repository.url);
        if let Some(actual) = self.completed.get(&key) {
            if expected_id.is_some_and(|expected| expected != actual) {
                return Err(
                    "A dependency repository resolved to an unexpected mod identity.".into(),
                );
            }
            return Ok(());
        }
        if !self.visiting.insert(key.clone()) {
            return Err(cycle(&repository.url));
        }
        if depth > 0 {
            self.dependency_count += 1;
            if self.dependency_count > MAX_DEPENDENCY_REPOSITORIES {
                return Err(format!(
                    "Repository dependency count exceeds the safe limit of {MAX_DEPENDENCY_REPOSITORIES}."
                ));
            }
        }

        let artifact = self.import(&repository, expected_id, depth)?;
        let record = artifact.record.as_ref().ok_or("Missing mod record")?;
        let required = repository.review.dependencies.iter();
        for (dependency, imported) in required.zip(&record.dependencies) {
            self.visit_dependency(dependency, imported.mod_id.as_str(), depth + 1)?;
        }

        self.visiting.remove(&key);
        self.completed.insert(key, record.key.mod_id.to_string());
        self.output.push(artifact);
        Ok(())
    }

    fn import(
        &self,
        repository: &DetachedRepository,
        expected_id: Option<&str>,
        depth: usize,
    ) -> Result<Artifact, String> {
        let imported = self
            .package(repository)
            .map_err(|error| error.to_string())?;
        let record = (self.verify)(display_path(&imported.package_path))?;
        let actual_id = record.key.mod_id.as_str();
        if let Some(expected) = expected_id.filter(|expected| *expected != actual_id) {
            return Err(format!(
                "Downloaded dependency identity mismatch: expected {expected}, received {actual_id}."
            ));
        }
        if repository.review.dependencies.len() != record.dependencies.len() {
            return Err(
                "Dependency metadata changed while translating the reviewed repository.".into(),
            );
        }
        let kind = if depth == 0 {
            self.root_kind
        } else {
            "git-repository"
        };
        Ok(Artifact {
            path: imported.package_path,
            kind: kind.to_owned(),
            sha256: imported.package_sha256,
            size: imported.package_size,
            record: Some(record),
        })
    }

    fn package(&self, repository: &DetachedRepository) -> Result<RepositoryImport, ImportError> {
        let copies = packages(&copies_of(&repository.url, self.installed));
        // Next to the folder of this job, because they can need several days.
        let downloads = self.staging.parent().unwrap_or(self.staging);
        repository.download(downloads, &copies, self.progress)?;
        let imported = repository.finish(self.artifacts, Some(self.game), self.progress)?;
        if !repository.review.is_collection {
            // The other mods of a collection still need them.
            repository.forget_download()?;
        }
        Ok(imported)
    }

    fn visit_dependency(
        &mut self,
        dependency: &RepositoryDependencyReview,
        expected_id: &str,
        depth: usize,
    ) -> Result<(), String> {
        let key = repository_key(&dependency.url);
        if let Some(actual) = self.completed.get(&key) {
            if actual != expected_id {
                return Err("A shared dependency resolved to inconsistent mod identities.".into());
            }
            return Ok(());
        }
        if self.visiting.contains(&key) {
            return Err(cycle(&dependency.url));
        }
        (self.progress)("dependencies", self.dependency_count as u64, None);
        let repository = (self.load)(&dependency.url, self.checkouts).map_err(|error| {
            format!(
                "Could not review dependency {} ({}): {error}",
                dependency.name, dependency.url
            )
        })?;
        self.visit(repository, Some(expected_id), depth)
    }
}

fn cycle(url: &str) -> String {
    format!("Repository dependency cycle detected at {url}.")
}

/// Downloads the last version of a repository. When it is an installed mod, only what changes is
/// downloaded, and it keeps the same optional parts. Nobody chose the ones of the other mods, so
/// they are left out.
pub(super) fn download_repository(
    url: &str,
    directory: &Path,
    installed: &[InstalledMod],
    progress: &dyn Fn(&str, u64, Option<u64>),
) -> Result<DetachedRepository, String> {
    let copies = copies_of(url, installed);
    let mut repository = inspect_new_version(url, &packages(&copies), directory, progress)
        .map(PreparedRepository::detach)
        .map_err(|error| error.to_string())?;
    let options = copies.iter().flat_map(|copy| copy.options.clone());
    let options: Vec<_> = options.collect();
    match repository.choose_options(&options) {
        // It only has optional parts, and it is better to have all of them than none.
        Ok(()) | Err(ImportError::NothingChosen) => Ok(repository),
        Err(error) => Err(error.to_string()),
    }
}

/// The mods of the library that were made from a repository.
pub(super) fn copies_of<'a>(url: &str, installed: &'a [InstalledMod]) -> Vec<&'a InstalledMod> {
    let Ok(url) = Url::parse(url) else {
        return Vec::new();
    };
    let prefix = package_id_prefix(&url) + ".";
    let copies = installed.iter().filter(|copy| copy.id.starts_with(&prefix));
    copies.collect()
}

fn packages(copies: &[&InstalledMod]) -> Vec<PathBuf> {
    copies.iter().map(|copy| copy.package.clone()).collect()
}

pub(super) fn import_repository_graph(
    repository: DetachedRepository,
    directory: &Path,
    selected_game: Option<String>,
    installed: &[InstalledMod],
    progress: &dyn Fn(&str, u64, Option<u64>),
    verify: &dyn Fn(String) -> Result<PackageRecord, String>,
    kind: &str,
) -> Result<Vec<Artifact>, String> {
    let load =
        |url: &str, directory: &Path| download_repository(url, directory, installed, progress);
    import_repository_graph_with(
        repository,
        directory,
        selected_game,
        installed,
        progress,
        verify,
        &load,
        kind,
    )
}

#[allow(clippy::too_many_arguments)]
pub(super) fn import_repository_graph_with(
    repository: DetachedRepository,
    directory: &Path,
    selected_game: Option<String>,
    installed: &[InstalledMod],
    progress: &dyn Fn(&str, u64, Option<u64>),
    verify: &dyn Fn(String) -> Result<PackageRecord, String>,
    load: &RepositoryLoader<'_>,
    root_kind: &str,
) -> Result<Vec<Artifact>, String> {
    let game = selected_game
        .or_else(|| repository.review.detected_game.clone())
        .ok_or("Select the target game before importing this repository.")?;
    let checkouts = directory.join("dependencies");
    let artifacts = directory.join("artifacts");
    fs::create_dir_all(&checkouts).map_err(|error| error.to_string())?;
    fs::create_dir_all(&artifacts).map_err(|error| error.to_string())?;
    let mut graph = DependencyGraph {
        staging: directory,
        checkouts: &checkouts,
        artifacts: &artifacts,
        game: &game,
        installed,
        progress,
        verify,
        load,
        visiting: BTreeSet::new(),
        completed: BTreeMap::new(),
        dependency_count: 0,
        output: Vec::new(),
        root_kind,
    };
    graph.visit(repository, None, 0)?;
    Ok(graph.output)
}
