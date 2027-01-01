//! Creates a `.khmod` package from a repository with a `mod.yml`.

mod ds;
mod format;
mod generated;
mod missing;
mod operations;
mod paks;
mod sources;
mod videos;
mod write;

use std::fs;
use std::path::Path;
use url::Url;

pub(crate) use self::format::PackageDependency;
use self::format::{PackageManifest, PackageVariant};
pub(crate) use self::missing::leave_out;
use self::sources::Sources;
use crate::error::ImportError;
use crate::files::hash_file;
use crate::games::{map_game, resolve_manifest_game, select_collection_game};
use crate::identity::{scoped_repository_id, translate_dependencies};
use crate::limits::MAX_MANIFEST_BYTES;
pub(super) use crate::manifest::{LegacyManifest, NativeAsset, read_manifest};
use crate::ports;
use crate::prepared::{ImportProgress, RepositoryImport};
use crate::release::Fetched;

/// Increase it when the same repository must give a different package, so the
/// packages made before are not used again.
pub(crate) const RECIPE_REVISION: u32 = 58;

pub(crate) fn translate_checkout(
    root: &Path,
    url: &Url,
    commit: &str,
    packages_dir: &Path,
    selected_game: Option<&str>,
    progress: ImportProgress<'_>,
) -> Result<RepositoryImport, ImportError> {
    let manifest = read_manifest(root, url)?;
    let fetched = Fetched::read(root)?;
    if !manifest.download.is_empty() && fetched.is_none() {
        return Err(ImportError::MissingFiles);
    }
    let (game, edition) = resolve_manifest_game(&manifest, selected_game)?;
    let manifest = select_collection_game(manifest, game)?;
    let root = root.canonicalize()?;
    // The whole recipe is checked before any file is read or written.
    let mut assets = manifest.native_assets()?;
    leave_out(&root, &mut assets);
    if assets.is_empty() {
        let mut downloads = manifest.download.iter();
        return Err(if downloads.any(|wanted| wanted.option.is_some()) {
            ImportError::NothingChosen
        } else {
            ImportError::MissingFiles
        });
    }
    let id = scoped_repository_id(url, game);
    let ds_targets = manifest.is_also_for_ds.then(|| ds::targets(&assets));
    place(game, &manifest.title, &id, &mut assets)?;
    let dependencies = translate_dependencies(
        manifest.dependencies.as_deref().unwrap_or_default(),
        game,
        &id,
    )?;
    let generated = generated::compile(&root, &mut assets)?;
    let sources = Sources::collect(&root, &assets, generated, progress)?;
    let (operations, optional_groups) = operations::operations(&assets, &sources);
    let mut variants = vec![PackageVariant {
        id: format!("{game}-repository-recipe"),
        games: vec![game.to_owned()],
        editions: vec![edition.to_owned()],
        operations,
        optional_groups,
    }];
    if let Some(targets) = ds_targets {
        variants.push(ds::variant(assets.clone(), targets, &sources));
    }
    let mut build = commit[..commit.len().min(12)].to_owned();
    if let Some(fetched) = &fetched {
        build = format!("{build}.{}", fetched.mark);
    }
    let toml = toml::to_string(&PackageManifest {
        format_version: operations::format_version(&assets),
        id: id.clone(),
        name: manifest.title.clone(),
        version: format!("0.0.0+git.{build}"),
        authors: vec![author(&manifest)],
        description: Some(description(&manifest, url, commit, game)),
        dependencies,
        variants,
    })?;
    if toml.len() as u64 > MAX_MANIFEST_BYTES {
        return Err(ImportError::ManifestTooLarge);
    }
    let output = packages_dir.join(format!("{id}-{build}-recipe{RECIPE_REVISION}.khmod"));
    let reused = output.exists();
    if !reused {
        let logo = manifest.logo.as_deref();
        write::write_package(&root, &toml, &sources, logo, &output, progress)?;
    }
    progress("hashing-package", 0, None);
    Ok(RepositoryImport {
        commit: commit.to_owned(),
        package_sha256: hash_file(&output, &output.to_string_lossy())?,
        package_size: fs::metadata(&output)?.len(),
        package_path: output,
        reused,
    })
}

/// Changes the targets of the games that do not read the mods from their packages.
pub(crate) fn place(
    game: &str,
    title: &str,
    id: &str,
    assets: &mut [NativeAsset],
) -> Result<(), ImportError> {
    ports::place(game, title, id, assets)?;
    videos::place(game, assets)?;
    paks::place(game, assets)
}

fn author(manifest: &LegacyManifest) -> String {
    manifest
        .original_author
        .clone()
        .filter(|author| !author.trim().is_empty())
        .unwrap_or_else(|| "Autor del repositorio".to_owned())
}

fn description(manifest: &LegacyManifest, url: &Url, commit: &str, game: &str) -> String {
    let declared = manifest
        .game
        .as_deref()
        .is_some_and(|game| map_game(game).is_ok());
    format!(
        "{}\nOrigen: {url} @ {commit}. Juego {game} ({}).",
        manifest.description.as_deref().unwrap_or_default(),
        if declared {
            "declarado en mod.yml"
        } else {
            "seleccionado por el usuario"
        }
    )
}
