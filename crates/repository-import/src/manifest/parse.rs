//! Reads a `mod.yml` and rejects what is unsafe or malformed.

use serde_yaml_ng::Value;
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::Path;
use url::Url;

use super::convert::MAX_OPTION_NAME;
use super::motionset::LegacyMotionsetType;
use super::schema::{Asset, Download, LegacyDependency, LegacyManifest, Source};
use crate::error::ImportError;
use crate::files::{name_on_disk, safe_virtual_path, validate_text};
use crate::games::without_collection;
use crate::identity::ARCHIVE_HOST;
use crate::limits::{MAX_ASSETS, MAX_MANIFEST_BYTES};
use crate::ports;
use crate::release::Fetched;
use crate::seed;

const MAX_DEPTH: usize = 32;
const MAX_VALUES: usize = 500_000;
const MAX_DEPENDENCIES: usize = 1_024;
const MAX_COLLECTION_GAMES: usize = 32;
const MAX_PREFERENCES: usize = 256;
const MAX_DOWNLOADS: usize = 256;

/// Reads the `mod.yml` of the repository at `url`, which was downloaded to `root`.
///
/// The mods of the PC ports do not have one.
pub(crate) fn read_manifest(root: &Path, url: &Url) -> Result<LegacyManifest, ImportError> {
    if let Some(mut manifest) = ports::read_manifest(root)? {
        if manifest.title.is_empty() {
            manifest.title = repository_name(url).to_owned();
        }
        return Ok(manifest);
    }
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
    let mut manifest = parse(&bytes)?;
    if manifest.title.is_empty() {
        manifest.title = repository_name(url).to_owned();
    }
    let sources = manifest.assets.iter_mut();
    for source in sources.flat_map(|asset| &mut asset.source) {
        find_file(root, source);
    }
    if let Some(fetched) = Fetched::read(root)? {
        fetched.complete(root, &mut manifest)?;
    }
    manifest.seed = seed::complete(root, &mut manifest)?;
    Ok(manifest)
}

fn repository_name(url: &Url) -> &str {
    let name = url.path().trim_end_matches('/').rsplit('/').next();
    let name = name.unwrap_or_default().trim_end_matches(".git");
    if name.is_empty() || url.host_str() == Some(ARCHIVE_HOST) {
        "Mod"
    } else {
        name
    }
}

/// Uses the capital letters of the real file, which matter on Linux.
fn find_file(root: &Path, source: &mut Source) {
    if source.source.is_empty()
        && let Some(name) = name_on_disk(root, &source.name)
    {
        source.name = name;
    }
    for child in &mut source.source {
        find_file(root, child);
    }
}

pub(crate) fn parse(bytes: &[u8]) -> Result<LegacyManifest, ImportError> {
    if bytes.len() as u64 > MAX_MANIFEST_BYTES {
        return Err(ImportError::ManifestTooLarge);
    }
    let bytes = &*without_empty_assets(bytes);
    check_yaml(bytes)?;
    // Reading the text again keeps names such as `121`, which would be numbers above.
    let mut manifest: LegacyManifest = serde_yaml_ng::from_slice(bytes)
        .map_err(|error| ImportError::Manifest(error.to_string()))?;
    if !manifest.title.trim().is_empty() {
        validate_text("title", &manifest.title)?;
    }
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
    if manifest.assets.is_empty() && manifest.download.is_empty() {
        return Err(ImportError::Manifest("missing field `assets`".into()));
    }
    for download in &mut manifest.download {
        check_download(download)?;
    }
    check_groups(&manifest.download)?;
    if manifest.assets.len() > MAX_ASSETS
        || manifest.download.len() > MAX_DOWNLOADS
        || manifest.collection_games.len() > MAX_COLLECTION_GAMES
        || manifest.preferences.len() > MAX_PREFERENCES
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
    without_collection(manifest)
}

/// The size is checked before the text is used, because YAML aliases can turn a small file into a
/// huge one.
pub(crate) fn check_yaml(bytes: &[u8]) -> Result<(), ImportError> {
    let value: Value = serde_yaml_ng::from_slice(bytes)
        .map_err(|error| ImportError::Manifest(error.to_string()))?;
    check_size(&value, 0, &mut { MAX_VALUES })
}

/// Some authors leave an empty `assets:` before the good one, and YAML does not allow the same
/// key twice.
fn without_empty_assets(bytes: &[u8]) -> Cow<'_, [u8]> {
    let mut result = Cow::Borrowed(bytes);
    let mut empty = None;
    let mut start = 0;
    for line in bytes.split_inclusive(|byte| matches!(byte, b'\n' | b'\r')) {
        let text = line.trim_ascii();
        let is_assets = line.starts_with(b"assets:") && text == b"assets:";
        if is_assets && let Some(place) = empty {
            let end = place + text.len();
            result.to_mut()[place..end].fill(b' ');
        }
        if is_assets {
            empty = Some(start);
        } else if !text.is_empty() && !text.starts_with(b"#") {
            empty = None;
        }
        start += line.len();
    }
    result
}

/// Some tools write every field, also the ones without a value.
fn remove_empty_fields(extra: &mut BTreeMap<String, Value>) {
    extra.retain(|_, value| match value {
        Value::Null | Value::Bool(false) => false,
        Value::String(text) => !text.is_empty(),
        Value::Sequence(values) => !values.is_empty(),
        _ => true,
    });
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

pub(crate) fn normalize_dependency_name(name: &str) -> Result<String, ImportError> {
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

fn check_download(download: &mut Download) -> Result<(), ImportError> {
    validate_text("download", &download.file)?;
    if download.group.is_some() && download.option.is_none() {
        return Err(ImportError::Manifest(
            "A download with a group must also have an option.".into(),
        ));
    }
    let names = [
        ("option", &mut download.option),
        ("group", &mut download.group),
    ];
    for (field, name) in names {
        let Some(name) = name else { continue };
        *name = name.trim().to_owned();
        validate_text(field, name)?;
        if name.chars().count() > MAX_OPTION_NAME {
            return Err(ImportError::Manifest(format!(
                "the {field} field is too long"
            )));
        }
    }
    Ok(())
}

/// One option cannot be in two groups.
fn check_groups(downloads: &[Download]) -> Result<(), ImportError> {
    let mut groups = BTreeMap::new();
    for download in downloads {
        let Some(option) = &download.option else {
            continue;
        };
        if *groups.entry(option).or_insert(&download.group) != &download.group {
            return Err(ImportError::Manifest(format!(
                "All the files of the option {option} must have the same group."
            )));
        }
    }
    Ok(())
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
    check_motionset(&mut asset.motionset_type, Some(&asset.method))?;
    remove_empty_fields(&mut asset.extra);
    for target in &mut asset.multi {
        remove_empty_fields(&mut target.extra);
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

fn check_motionset(
    kind: &mut Option<LegacyMotionsetType>,
    method: Option<&str>,
) -> Result<(), ImportError> {
    if kind.is_none() || matches!(method, Some("bar" | "binarc")) {
        return Ok(());
    }
    if *kind == Some(LegacyMotionsetType::Default) {
        *kind = None;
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
    remove_empty_fields(&mut source.extra);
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
    check_motionset(&mut source.motionset_type, source.method.as_deref())?;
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
