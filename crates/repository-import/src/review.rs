//! Describes a repository before the user decides to import it.

use moogle_product_catalog::{DAYS_DS, has_loose_files};
use moogle_source_download::Releases;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::path::Path;
use tempfile::TempDir;
use url::Url;

use crate::error::ImportError;
use crate::games::{known_game, select_collection_game, validate_collection_scope};
use crate::manifest::{Asset, LegacyDependency, LegacyManifest, NativeAsset, read_manifest};
use crate::options::{RepositoryOption, options_of};
use crate::package::{leave_out, place};
use crate::prepared::{ImportProgress, PreparedRepository};
use crate::presentation;
use crate::release::{ReleaseDownload, choose, clear, has_places};
use crate::script_review::{self, ScriptReview};
use crate::seed::Seed;

/// What the user sees before importing a repository.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RepositoryReview {
    pub token: String,
    pub title: String,
    #[serde(default)]
    pub author: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub previews: Vec<String>,
    pub declared_game: Option<String>,
    pub detected_game: Option<String>,
    /// More games where the same mod works.
    #[serde(default)]
    pub other_games: Vec<String>,
    #[serde(default)]
    pub is_collection: bool,
    #[serde(default)]
    pub supported_games: Vec<String>,
    #[serde(default)]
    pub importable_games: Vec<String>,
    #[serde(default)]
    pub disabled_optional_assets: usize,
    pub commit: String,
    pub warnings: Vec<String>,
    #[serde(default)]
    pub dependencies: Vec<RepositoryDependencyReview>,
    pub can_import: bool,
    /// What is left to download, in bytes.
    #[serde(default)]
    pub download_size: u64,
    /// The parts that the player can choose.
    #[serde(default)]
    pub options: Vec<RepositoryOption>,
    /// The player, when the mod is a seed of Archipelago.
    #[serde(default)]
    pub seed: Option<Seed>,
    pub scripts: Vec<ScriptReview>,
    pub scripts_truncated: bool,
    pub files: Vec<String>,
}

/// Another repository that the mod needs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RepositoryDependencyReview {
    pub name: String,
    pub url: String,
    /// The player already has it.
    #[serde(default)]
    pub is_installed: bool,
}

pub(crate) fn prepare_checkout(
    checkout: TempDir,
    url: Url,
    commit: String,
    releases: &dyn Releases,
    progress: ImportProgress<'_>,
) -> Result<PreparedRepository, ImportError> {
    progress("reviewing", 0, None);
    clear(checkout.path())?;
    let manifest = read_manifest(checkout.path(), &url)?;
    let release = if manifest.download.is_empty() {
        None
    } else {
        Some(choose(releases, &url, &manifest)?)
    };
    let collection_games = validate_collection_scope(&manifest)?;
    let is_collection = collection_games.is_some();
    let mut warnings = manifest.notes.clone();
    let dependencies = review_dependencies(manifest.dependencies.as_deref().unwrap_or_default());
    if !dependencies.is_empty() {
        warnings.push(
            "This mod declares dependencies. They will be reviewed and imported together after confirmation."
                .to_owned(),
        );
    }
    let supported_games = collection_games.unwrap_or_default();
    let mut reviewer = Reviewer {
        root: checkout.path(),
        waits_for_files: release.is_some(),
        has_missing_files: false,
        warnings: &mut warnings,
    };
    let importable_games = reviewer.importable_games(&manifest, &supported_games);
    let can_import = if is_collection {
        !importable_games.is_empty()
    } else {
        reviewer.check_recipe(&manifest)
    };
    if reviewer.has_missing_files {
        warnings.push(
            "Faltan archivos del mod en su repositorio. Esos cambios no se incluyen.".to_owned(),
        );
    }
    if manifest.has_extra_files() {
        warnings.push(
            "Algunos cambios indican varios archivos para el mismo sitio. Solo se usa el primero."
                .to_owned(),
        );
    }
    let disabled_optional_assets = manifest
        .assets
        .iter()
        .filter(|asset| asset.is_used() && asset.collection_optional && asset.condition.is_none())
        .count();
    if manifest.assets.iter().any(Asset::has_japanese_scenes) {
        warnings.push("Los textos en japonés de las escenas no se incluyen todavía.".to_owned());
    }
    if disabled_optional_assets > 0 {
        warnings.push(format!(
            "{disabled_optional_assets} optional collection asset(s) remain disabled by default."
        ));
    }
    let mut files = manifest.target_paths().into_iter().collect::<BTreeSet<_>>();
    if let Some(release) = &release {
        files.extend(release.names().map(str::to_owned));
    }
    // The ports run the scripts of their mods with their own limits.
    let detected = manifest.game.as_deref().and_then(known_game);
    let is_for_port = detected.is_some_and(has_loose_files);
    if !is_for_port && files.iter().any(|target| privileged_target(target)) {
        warnings.push("Incluye scripts o binarios. Se importan solo como contenido inerte; no se ejecutan ni se instalan automáticamente.".to_owned());
    }
    let (scripts, scripts_truncated) = script_review::inspect(checkout.path(), &manifest)?;
    let (icon, previews, declared_logo_loaded) =
        presentation::review_artwork(checkout.path(), manifest.logo.as_deref());
    if manifest.logo.is_some() && !declared_logo_loaded {
        warnings.push(
            "The declared logo could not be read as a supported bounded raster; a conventional icon is used when available."
                .to_owned(),
        );
    }
    let detected_game = detected.filter(|_| !is_collection).map(str::to_owned);
    let other_games = manifest.is_also_for_ds.then(|| DAYS_DS.to_owned());
    let options = options_of(&manifest, release.as_ref());
    let review = RepositoryReview {
        token: format!(
            "{:x}",
            Sha256::digest(checkout.path().to_string_lossy().as_bytes())
        ),
        title: manifest.title,
        author: manifest.original_author.map(|text| shorten(&text, 512)),
        description: manifest.description.map(|text| shorten(&text, 16_384)),
        icon,
        previews,
        declared_game: manifest.game,
        detected_game,
        other_games: other_games.into_iter().collect(),
        is_collection,
        supported_games,
        importable_games,
        disabled_optional_assets,
        commit: commit.clone(),
        warnings,
        dependencies,
        can_import,
        download_size: release.as_ref().map_or(0, ReleaseDownload::size),
        options,
        seed: manifest.seed,
        scripts,
        scripts_truncated,
        files: files.into_iter().collect(),
    };
    Ok(PreparedRepository {
        checkout,
        url,
        commit,
        review,
        release,
    })
}

/// Finds out which parts of a recipe can be imported.
struct Reviewer<'a> {
    root: &'a Path,
    /// The files of the release are not here yet.
    waits_for_files: bool,
    has_missing_files: bool,
    warnings: &'a mut Vec<String>,
}

impl Reviewer<'_> {
    /// The games of a collection whose changes are all supported.
    fn importable_games(&mut self, manifest: &LegacyManifest, games: &[String]) -> Vec<String> {
        let mut importable = Vec::new();
        for game in games {
            match select_collection_game(manifest.clone(), game)
                .and_then(|selected| self.check_assets(&selected))
            {
                Ok(()) => importable.push(game.clone()),
                Err(error) => self.warnings.push(format!(
                    "Collection game {game} is not importable yet: {error}"
                )),
            }
        }
        importable
    }

    /// Whether the mod can be imported. When it cannot, adds the reasons.
    fn check_recipe(&mut self, manifest: &LegacyManifest) -> bool {
        let methods = manifest.unsupported_methods();
        if !methods.is_empty() {
            let methods = methods.into_iter().collect::<Vec<_>>().join(", ");
            self.warnings
                .push(format!("Unsupported operations: {methods}"));
        }
        self.warnings.extend(manifest.copy_blockers());
        let Err(error) = self.check_assets(manifest) else {
            return true;
        };
        self.warnings
            .push(format!("This recipe is not importable yet: {error}"));
        false
    }

    fn check_assets(&mut self, manifest: &LegacyManifest) -> Result<(), ImportError> {
        if !self.waits_for_files {
            self.has_missing_files |= check_assets(self.root, manifest)?;
            return Ok(());
        }
        if !manifest.assets.is_empty() {
            return supported_assets(manifest).map(|_| ());
        }
        let game = manifest.game.as_deref().and_then(known_game);
        if !has_places(game.ok_or(ImportError::DownloadNeedsGame)?) {
            return Err(ImportError::DownloadNeedsAssets);
        }
        Ok(())
    }
}

/// Checks that the changes of a recipe can be made. Returns whether any of its files is missing.
pub(crate) fn check_assets(root: &Path, manifest: &LegacyManifest) -> Result<bool, ImportError> {
    let mut assets = supported_assets(manifest)?;
    let has_missing_files = leave_out(root, &mut assets);
    if assets.is_empty() {
        return Err(ImportError::MissingFiles);
    }
    Ok(has_missing_files)
}

fn supported_assets(manifest: &LegacyManifest) -> Result<Vec<NativeAsset>, ImportError> {
    let assets = manifest.native_assets()?;
    if let Some(game) = manifest.game.as_deref().and_then(known_game) {
        // Only to know whether that game accepts them.
        place(game, "", "", &mut assets.clone())?;
    }
    Ok(assets)
}

fn shorten(text: &str, limit: usize) -> String {
    text.chars().take(limit).collect()
}

pub(crate) fn review_dependencies(
    dependencies: &[LegacyDependency],
) -> Vec<RepositoryDependencyReview> {
    dependencies
        .iter()
        .map(|dependency| RepositoryDependencyReview {
            name: dependency.name.clone(),
            url: match dependency.url {
                Some(url) => url.to_owned(),
                None => format!("https://github.com/{}", dependency.name),
            },
            is_installed: false,
        })
        .collect()
}

/// Files that can run code.
pub(crate) fn privileged_target(target: &str) -> bool {
    let target = target.to_ascii_lowercase();
    target.starts_with("scripts/")
        || [".lua", ".dll", ".exe", ".bat", ".cmd", ".ps1"]
            .iter()
            .any(|extension| target.ends_with(extension))
}
