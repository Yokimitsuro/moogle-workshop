//! Reads a `mod.yml` and rejects what is unsafe or malformed.

use serde_yaml_ng::Value;
use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::Path;

use super::schema::{Asset, LegacyDependency, LegacyManifest, Source};
use crate::error::ImportError;
use crate::files::{safe_virtual_path, validate_text};
use crate::limits::{MAX_ASSETS, MAX_MANIFEST_BYTES};

const MAX_DEPTH: usize = 32;
const MAX_VALUES: usize = 500_000;
const MAX_DEPENDENCIES: usize = 1_024;
const MAX_COLLECTION_GAMES: usize = 32;

/// Reads the `mod.yml` of a repository.
pub(crate) fn read_manifest(root: &Path) -> Result<LegacyManifest, ImportError> {
    let path = root.join("mod.yml");
    let metadata = fs::symlink_metadata(&path).map_err(|error| match error.kind() {
        io::ErrorKind::NotFound => ImportError::MissingManifest,
        _ => ImportError::Io(error),
    })?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(ImportError::UnsupportedFile("mod.yml".to_owned()));
    }
    if metadata.len() > MAX_MANIFEST_BYTES {
        return Err(ImportError::ManifestTooLarge);
    }
    let mut bytes = Vec::new();
    File::open(&path)?
        .take(MAX_MANIFEST_BYTES + 1)
        .read_to_end(&mut bytes)?;
    parse(&bytes)
}

pub(crate) fn parse(bytes: &[u8]) -> Result<LegacyManifest, ImportError> {
    if bytes.len() as u64 > MAX_MANIFEST_BYTES {
        return Err(ImportError::ManifestTooLarge);
    }
    // The size is checked before the recipe is read, because YAML aliases can
    // turn a small file into a huge one.
    let value: Value = serde_yaml_ng::from_slice(bytes)
        .map_err(|error| ImportError::Manifest(error.to_string()))?;
    check_size(&value, 0, &mut { MAX_VALUES })?;
    // Reading the text again keeps names such as `121`, which would be numbers above.
    let mut manifest: LegacyManifest = serde_yaml_ng::from_slice(bytes)
        .map_err(|error| ImportError::Manifest(error.to_string()))?;
    validate_text("title", &manifest.title)?;
    if manifest.specifications.is_some_and(|version| version > 1) {
        return Err(ImportError::Manifest(
            "This mod.yml uses a newer unsupported specification version.".into(),
        ));
    }
    if let Some(logo) = &mut manifest.logo {
        *logo = normalize_path(logo)?;
    }
    if let Some(dependencies) = &mut manifest.dependencies {
        normalize_dependencies(dependencies)?;
    }
    if manifest.assets.is_empty()
        || manifest.assets.len() > MAX_ASSETS
        || manifest.collection_games.len() > MAX_COLLECTION_GAMES
    {
        return Err(ImportError::TooLarge);
    }
    for game in &mut manifest.collection_games {
        *game = game.trim().to_owned();
        validate_text("collectionGames", game)?;
    }
    let mut targets = 0;
    for asset in &mut manifest.assets {
        targets += 1 + asset.multi.len();
        if targets > MAX_ASSETS {
            return Err(ImportError::TooLarge);
        }
        normalize_asset(asset)?;
    }
    Ok(manifest)
}

fn check_size(value: &Value, depth: usize, remaining: &mut usize) -> Result<(), ImportError> {
    if depth > MAX_DEPTH || *remaining == 0 {
        return Err(ImportError::TooLarge);
    }
    *remaining -= 1;
    match value {
        Value::Sequence(values) => values
            .iter()
            .try_for_each(|value| check_size(value, depth + 1, remaining)),
        Value::Mapping(values) => values.iter().try_for_each(|(key, value)| {
            check_size(key, depth + 1, remaining)?;
            check_size(value, depth + 1, remaining)
        }),
        Value::Tagged(_) => Err(ImportError::Manifest("YAML tags are not supported".into())),
        _ => Ok(()),
    }
}

fn normalize_dependencies(dependencies: &mut [LegacyDependency]) -> Result<(), ImportError> {
    if dependencies.len() > MAX_DEPENDENCIES {
        return Err(ImportError::TooLarge);
    }
    let mut unique = BTreeSet::new();
    for dependency in dependencies {
        dependency.name = normalize_dependency_name(&dependency.name)?;
        if !unique.insert(dependency.name.clone()) {
            return Err(ImportError::Manifest(
                "A dependency may only be declared once.".into(),
            ));
        }
    }
    Ok(())
}

fn normalize_dependency_name(name: &str) -> Result<String, ImportError> {
    let name = name.trim().trim_end_matches(".git").to_ascii_lowercase();
    let mut parts = name.split('/');
    let owner = parts.next().unwrap_or_default();
    let repository = parts.next().unwrap_or_default();
    let valid_part = |part: &str| {
        !part.is_empty()
            && part.len() <= 100
            && !matches!(part, "." | "..")
            && part.bytes().all(is_identifier_byte)
    };
    if parts.next().is_some() || !valid_part(owner) || !valid_part(repository) {
        return Err(ImportError::Manifest(
            "A dependency name must use the portable GitHub owner/repository form.".into(),
        ));
    }
    Ok(format!("{owner}/{repository}"))
}

fn normalize_asset(asset: &mut Asset) -> Result<(), ImportError> {
    asset.name = normalize_path(&asset.name)?;
    validate_text("method", &asset.method)?;
    asset.platform = asset
        .platform
        .take()
        .map(|platform| normalize_platform(&platform))
        .transpose()?
        .flatten();
    if asset.motionset_type.is_some() {
        check_motionset(Some(&asset.method))?;
    }
    for target in &mut asset.multi {
        target.name = normalize_path(&target.name)?;
    }
    for source in &mut asset.source {
        normalize_source(source)?;
    }
    if let Some(package) = &mut asset.package {
        if package.is_empty() || package.len() > 128 || !package.bytes().all(is_identifier_byte) {
            return Err(ImportError::Manifest(
                "An asset package must be a portable identifier.".into(),
            ));
        }
        package.make_ascii_lowercase();
    }
    if let Some(game) = &mut asset.game {
        *game = game.trim().to_owned();
        validate_text("asset.game", game)?;
    }
    Ok(())
}

/// `None` when the asset is for every platform.
fn normalize_platform(platform: &str) -> Result<Option<String>, ImportError> {
    let platform = platform.trim().to_ascii_lowercase();
    match platform.as_str() {
        "" | "both" => Ok(None),
        "pc" | "ps2" => Ok(Some(platform)),
        _ => Err(ImportError::Manifest(
            "An asset platform must be pc, ps2, both, or empty.".into(),
        )),
    }
}

fn check_motionset(method: Option<&str>) -> Result<(), ImportError> {
    if matches!(method, Some("bar" | "binarc")) {
        return Ok(());
    }
    Err(ImportError::Manifest(
        "motionsetType is valid only on a BAR or binarc recipe.".into(),
    ))
}

fn is_identifier_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.')
}

fn normalize_path(path: &str) -> Result<String, ImportError> {
    let path = path.replace('\\', "/");
    safe_virtual_path(&path)?;
    Ok(path)
}

fn normalize_source(source: &mut Source) -> Result<(), ImportError> {
    if let Some(method) = &source.method {
        validate_text("method", method)?;
        if source.source.is_empty() {
            return Err(ImportError::Manifest("a transform requires source".into()));
        }
    } else if source.name.is_empty() || !source.source.is_empty() {
        return Err(ImportError::Manifest(
            "a source file requires a name and cannot contain nested sources without a method"
                .into(),
        ));
    }
    if source.motionset_type.is_some() {
        check_motionset(source.method.as_deref())?;
    }
    if !source.name.is_empty() {
        source.name = normalize_path(&source.name)?;
    }
    if let Some(highdef) = &mut source.highdef {
        *highdef = normalize_path(highdef)?;
    }
    for child in &mut source.source {
        normalize_source(child)?;
    }
    Ok(())
}
