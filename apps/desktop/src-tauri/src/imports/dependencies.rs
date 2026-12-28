use moogle_library::PackageRecord;
use moogle_repository_import::{DetachedRepository, inspect_repository_with_progress};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use super::messages::Artifact;
use crate::host::display_path;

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
    checkouts: &'a Path,
    artifacts: &'a Path,
    game: &'a str,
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
    fn visit(
        &mut self,
        repository: DetachedRepository,
        expected_id: Option<&str>,
        depth: usize,
        is_root: bool,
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
            return Err(format!(
                "Repository dependency cycle detected at {}.",
                repository.url
            ));
        }
        if !is_root {
            self.dependency_count += 1;
            if self.dependency_count > MAX_DEPENDENCY_REPOSITORIES {
                return Err(format!(
                    "Repository dependency count exceeds the safe limit of {MAX_DEPENDENCY_REPOSITORIES}."
                ));
            }
        }

        let imported = repository
            .finish(self.artifacts, Some(self.game), self.progress)
            .map_err(|error| error.to_string())?;
        let record = (self.verify)(display_path(&imported.package_path))?;
        let actual_id = record.key.mod_id.to_string();
        if expected_id.is_some_and(|expected| expected != actual_id) {
            return Err(format!(
                "Downloaded dependency identity mismatch: expected {}, received {}.",
                expected_id.unwrap_or_default(),
                actual_id
            ));
        }
        if repository.review.dependencies.len() != record.dependencies.len() {
            return Err(
                "Dependency metadata changed while translating the reviewed repository.".into(),
            );
        }
        let dependencies = repository
            .review
            .dependencies
            .iter()
            .cloned()
            .zip(
                record
                    .dependencies
                    .iter()
                    .map(|dependency| dependency.mod_id.to_string()),
            )
            .collect::<Vec<_>>();
        for (dependency, dependency_id) in dependencies {
            let dependency_key = repository_key(&dependency.url);
            if let Some(actual) = self.completed.get(&dependency_key) {
                if actual != &dependency_id {
                    return Err(
                        "A shared dependency resolved to inconsistent mod identities.".into(),
                    );
                }
                continue;
            }
            if self.visiting.contains(&dependency_key) {
                return Err(format!(
                    "Repository dependency cycle detected at {}.",
                    dependency.url
                ));
            }
            (self.progress)("dependencies", self.dependency_count as u64, None);
            let dependency_repository =
                (self.load)(&dependency.url, self.checkouts).map_err(|error| {
                    format!(
                        "Could not review dependency {} ({}): {error}",
                        dependency.name, dependency.url
                    )
                })?;
            self.visit(
                dependency_repository,
                Some(&dependency_id),
                depth + 1,
                false,
            )?;
        }

        self.visiting.remove(&key);
        self.completed.insert(key, actual_id);
        self.output.push(Artifact {
            path: imported.package_path,
            kind: if is_root {
                self.root_kind.to_owned()
            } else {
                "git-repository".into()
            },
            sha256: imported.package_sha256,
            size: imported.package_size,
            record: Some(record),
        });
        Ok(())
    }
}

pub(super) fn import_repository_graph(
    repository: DetachedRepository,
    directory: &Path,
    selected_game: Option<String>,
    progress: &dyn Fn(&str, u64, Option<u64>),
    verify: &dyn Fn(String) -> Result<PackageRecord, String>,
    kind: &str,
) -> Result<Vec<Artifact>, String> {
    let load = |url: &str, directory: &Path| -> Result<DetachedRepository, String> {
        inspect_repository_with_progress(url, directory, progress)
            .map(|repository| repository.detach())
            .map_err(|error| error.to_string())
    };
    import_repository_graph_with(
        repository,
        directory,
        selected_game,
        progress,
        verify,
        &load,
        kind,
    )
}

pub(super) fn import_repository_graph_with(
    repository: DetachedRepository,
    directory: &Path,
    selected_game: Option<String>,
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
        checkouts: &checkouts,
        artifacts: &artifacts,
        game: &game,
        progress,
        verify,
        load,
        visiting: BTreeSet::new(),
        completed: BTreeMap::new(),
        dependency_count: 0,
        output: Vec::new(),
        root_kind,
    };
    graph.visit(repository, None, 0, true)?;
    Ok(graph.output)
}
