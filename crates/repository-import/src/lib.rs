//! Independent importer for public, declarative legacy repositories.
//!
//! No third-party code or runtime is used. The translator consumes only the
//! documented `mod.yml` data contract.

use git2::build::{CloneLocal, RepoBuilder};
use git2::{AutotagOption, FetchOptions, ProxyOptions, RemoteCallbacks, RemoteRedirect};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, ToSocketAddrs};
use std::path::{Component, Path, PathBuf};
use tempfile::{Builder as TempBuilder, NamedTempFile, TempDir};
use thiserror::Error;
use url::Url;
use zip::write::SimpleFileOptions;

mod manifest;
mod presentation;
mod script_review;
use manifest::{
    LegacyDependency, LegacyManifest, LegacyMotionsetType, NativeAction, NativeListPatchKind,
    NativeMessageLanguage, NativeSelector, NativeSynthesisPatchKind,
};
pub use script_review::ScriptReview;

const MAX_RECEIVED_BYTES: usize = 2 * 1024 * 1024 * 1024;
const MAX_OBJECTS: usize = 100_000;
const MAX_ASSETS: usize = 50_000;
const MAX_MANIFEST_BYTES: u64 = 16 * 1024 * 1024;
const MAX_SOURCE_BYTES: u64 = 4 * 1024 * 1024 * 1024;
const MAX_TOTAL_BYTES: u64 = 16 * 1024 * 1024 * 1024;
const MAX_ARCHIVE_BYTES: u64 = 4 * 1024 * 1024 * 1024;
const MAX_ARCHIVE_ENTRIES: usize = 100_000;
const MAX_COMPRESSION_RATIO: u64 = 200;
/// Game files can be almost empty, so only large entries are suspicious.
const COMPRESSION_RATIO_GRACE: u64 = 64 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepositoryImport {
    pub package_path: PathBuf,
    pub commit: String,
    pub package_sha256: String,
    pub package_size: u64,
    pub reused: bool,
}

/// Metadata displayed before the user imports a repository.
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
    pub scripts: Vec<ScriptReview>,
    pub scripts_truncated: bool,
    pub files: Vec<String>,
}

/// A normalized public repository dependency declared by `mod.yml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RepositoryDependencyReview {
    pub name: String,
    pub url: String,
}

/// App-owned checkout kept alive between review and explicit import.
pub struct PreparedRepository {
    checkout: TempDir,
    url: Url,
    commit: String,
    review: RepositoryReview,
}

/// A worker-owned checkout transferred to a parent-owned temporary directory.
/// Never accept this descriptor from an untrusted frontend.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DetachedRepository {
    pub checkout: PathBuf,
    pub url: String,
    pub commit: String,
    pub review: RepositoryReview,
}

pub type ImportProgress<'a> = &'a dyn Fn(&str, u64, Option<u64>);

impl DetachedRepository {
    /// Reads the exact bounded source inspected earlier; a changed digest is rejected.
    pub fn reviewed_script(&self, index: usize) -> Result<Vec<u8>, ImportError> {
        let script = self
            .review
            .scripts
            .get(index)
            .ok_or(ImportError::TooLarge)?;
        safe_virtual_path(&script.source)?;
        let root = self.checkout.canonicalize()?;
        let mut path = root.clone();
        for part in script.source.split('/') {
            path.push(part);
            if fs::symlink_metadata(&path)?.file_type().is_symlink() {
                return Err(ImportError::UnsupportedFile(script.source.clone()));
            }
        }
        if !path.canonicalize()?.starts_with(&root) || !fs::metadata(&path)?.is_file() {
            return Err(ImportError::UnsafePath(script.source.clone()));
        }
        let mut bytes = Vec::new();
        File::open(path)?
            .take(256 * 1024 + 1)
            .read_to_end(&mut bytes)?;
        if bytes.len() > 256 * 1024 {
            return Err(ImportError::TooLarge);
        }
        let digest = format!("{:x}", Sha256::digest(&bytes));
        if script.sha256.as_deref() != Some(digest.as_str()) {
            return Err(ImportError::Manifest(
                "el script cambió después de la revisión".into(),
            ));
        }
        Ok(bytes)
    }

    pub fn finish(
        &self,
        output: &Path,
        selected_game: Option<&str>,
        progress: ImportProgress<'_>,
    ) -> Result<RepositoryImport, ImportError> {
        fs::create_dir_all(output)?;
        let url =
            Url::parse(&self.url).map_err(|error| ImportError::InvalidUrl(error.to_string()))?;
        translate_checkout_observed(
            &self.checkout,
            &url,
            &self.commit,
            output,
            selected_game,
            progress,
        )
    }
}

impl PreparedRepository {
    /// The caller must own and clean the enclosing staging directory.
    pub fn detach(self) -> DetachedRepository {
        DetachedRepository {
            checkout: self.checkout.keep(),
            url: self.url.to_string(),
            commit: self.commit,
            review: self.review,
        }
    }

    pub fn review(&self) -> &RepositoryReview {
        &self.review
    }

    pub fn finish(
        &self,
        packages_dir: &Path,
        selected_game: Option<&str>,
    ) -> Result<RepositoryImport, ImportError> {
        fs::create_dir_all(packages_dir)?;
        translate_checkout(
            self.checkout.path(),
            &self.url,
            &self.commit,
            packages_dir,
            selected_game,
        )
    }
}

#[derive(Debug, Error)]
pub enum ImportError {
    #[error(
        "No se pudo acceder al repositorio público. Comprueba la URL exacta: puede no existir, ser privado o requerir permisos. No se ha leído su mod.yml."
    )]
    RepositoryUnavailable,
    #[error("El mod.yml no declara un juego reconocido. Selecciona el juego antes de importar.")]
    GameSelectionRequired,
    #[error(
        "El mod.yml declara '{declared}', pero se seleccionó '{selected}'. No se cambiará el juego declarado."
    )]
    GameMismatch { declared: String, selected: String },
    #[error("The collection does not include the selected game '{selected}'.")]
    CollectionGameMismatch { selected: String },
    #[error("The selected collection game has no enabled, compatible assets.")]
    EmptyCollectionGame,
    #[error("La URL del repositorio no es válida: {0}")]
    InvalidUrl(String),
    #[error("Por seguridad solo se admiten repositorios Git HTTPS públicos")]
    UnsafeUrl,
    #[error("El servidor Git no tiene una dirección pública segura")]
    UnsafeHost,
    #[error("No se pudo resolver el servidor Git: {0}")]
    Dns(String),
    #[error("No se pudo clonar el repositorio: {0}")]
    Git(#[from] git2::Error),
    #[error("El repositorio no contiene mod.yml en su raíz")]
    MissingManifest,
    #[error("mod.yml exceeds the 16 MiB safety limit")]
    ManifestTooLarge,
    #[error("El mod.yml no es compatible: {0}")]
    Manifest(String),
    #[error("El repositorio usa submódulos, que no se importan automáticamente")]
    Submodules,
    #[error("La operación '{0}' todavía no es compatible; solo se admite 'copy'")]
    UnsupportedMethod(String),
    #[error("El recurso '{0}' debe declarar exactamente un archivo source")]
    InvalidSourceCount(String),
    #[error("La ruta declarada '{0}' no es segura")]
    UnsafePath(String),
    #[error("Falta el archivo declarado '{0}'")]
    MissingSource(String),
    #[error("El archivo '{0}' es un enlace simbólico o no es un archivo normal")]
    UnsupportedFile(String),
    #[error(
        "El archivo '{0}' es un puntero Git LFS; publica los objetos en el repositorio o una release"
    )]
    GitLfs(String),
    #[error("El repositorio supera los límites seguros de tamaño u objetos")]
    TooLarge,
    #[error("Legacy game identifier '{0}' does not have a declared mapping yet")]
    UnsupportedGame(String),
    #[error("Error al leer o crear el paquete: {0}")]
    Io(#[from] io::Error),
    #[error("No se pudo crear el paquete ZIP: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error("The legacy ZIP archive is not a regular file")]
    InvalidArchiveFile,
    #[error("The legacy ZIP archive exceeds the 4 GiB safety limit")]
    ArchiveTooLarge,
    #[error("The legacy ZIP archive contains an unsafe entry: {0}")]
    UnsafeArchiveEntry(String),
    #[error(
        "The legacy ZIP archive must contain exactly one mod.yml at its root or inside one top-level folder"
    )]
    InvalidArchiveLayout,
    #[error("The legacy ZIP archive contains duplicate or case-colliding paths: {0}")]
    ArchivePathCollision(String),
    #[error("No se pudo serializar el paquete: {0}")]
    Toml(#[from] toml::ser::Error),
    #[error("BDX script compilation failed: {0}")]
    BdScript(#[from] moogle_formats_kh2_bdscript::BdScriptError),
    #[error("KH2 image compilation failed: {0}")]
    Kh2Image(#[from] moogle_formats_kh2_image::ImageError),
}

#[derive(Debug, Serialize)]
struct PackageManifest {
    format_version: u32,
    id: String,
    name: String,
    version: String,
    authors: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    description: Option<String>,
    dependencies: Vec<PackageDependency>,
    variants: Vec<PackageVariant>,
}

#[derive(Debug, Serialize)]
struct PackageDependency {
    id: String,
    requirement: &'static str,
    optional: bool,
}

#[derive(Debug, Serialize)]
struct PackageVariant {
    id: String,
    games: Vec<String>,
    editions: Vec<String>,
    operations: Vec<PackageOperation>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    optional_groups: Vec<PackageOptionalGroup>,
}

#[derive(Debug, Serialize)]
struct PackageOptionalGroup {
    id: String,
    name: String,
    operations: Vec<PackageOperation>,
}

#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum PackageOperation {
    Replace {
        target: PackageTarget,
        source: String,
        size: u64,
        sha256: String,
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        if_target_exists: bool,
    },
    CopyOriginal {
        target: PackageTarget,
        source: PackageTarget,
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        if_target_exists: bool,
    },
    ListPatch {
        target: PackageTarget,
        table: &'static str,
        source: String,
        size: u64,
        sha256: String,
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        if_target_exists: bool,
    },
    ListPatchSet {
        target: PackageTarget,
        table: &'static str,
        sources: Vec<PackageArchiveContent>,
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        if_target_exists: bool,
    },
    Transform {
        target: PackageTarget,
        recipe: PackageArchiveRecipe,
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        if_target_exists: bool,
    },
}

#[derive(Debug, Serialize)]
struct PackageArchiveRecipe {
    format: &'static str,
    entries: Vec<PackageArchiveEntry>,
}

#[derive(Debug, Serialize)]
struct PackageArchiveEntry {
    selector: PackageArchiveSelector,
    action: PackageArchiveAction,
}

#[derive(Debug, Serialize)]
#[serde(tag = "by", rename_all = "snake_case")]
enum PackageArchiveSelector {
    Position { position: u32 },
    Named { kind: u16, name: String },
    Name { name: String },
}

#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum PackageArchiveAction {
    Replace {
        source: String,
        size: u64,
        sha256: String,
    },
    CopyOriginal {
        source: PackageTarget,
    },
    ListPatch {
        table: &'static str,
        source: String,
        size: u64,
        sha256: String,
    },
    MessagePatch {
        format: &'static str,
        language: &'static str,
        source: String,
        size: u64,
        sha256: String,
    },
    SpawnPoint {
        source: String,
        size: u64,
        sha256: String,
    },
    AreaDataScript {
        sources: Vec<PackageArchiveContent>,
    },
    SynthesisPatch {
        format: &'static str,
        sources: Vec<PackageArchiveContent>,
    },
    Transform {
        recipe: Box<PackageArchiveRecipe>,
    },
}

#[derive(Debug, Serialize)]
struct PackageArchiveContent {
    source: String,
    size: u64,
    sha256: String,
}

#[derive(Debug, Serialize)]
struct PackageTarget {
    path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    partition: Option<String>,
}

#[derive(Debug, Clone)]
struct SourceInfo {
    data: SourceData,
    package_path: String,
    size: u64,
    sha256: String,
}

#[derive(Debug, Clone)]
enum SourceData {
    Repository(String),
    Generated(Vec<u8>),
}

fn native_action_contains_original_copy(action: &NativeAction) -> bool {
    match action {
        NativeAction::CopyOriginal(_) => true,
        NativeAction::Archive(tree) | NativeAction::BbsArc(tree) => tree
            .entries
            .iter()
            .any(|entry| native_action_contains_original_copy(&entry.action)),
        _ => false,
    }
}

/// Clones a public HTTPS repository into app-owned temporary storage and
/// translates a supported `mod.yml` into a verified-input `.khmod` archive.
pub fn import_repository(
    input: &str,
    staging_dir: &Path,
    packages_dir: &Path,
) -> Result<RepositoryImport, ImportError> {
    inspect_repository(input, staging_dir)?.finish(packages_dir, None)
}

/// Downloads once, reads only metadata and retains the checkout for confirmation.
pub fn inspect_repository(
    input: &str,
    staging_dir: &Path,
) -> Result<PreparedRepository, ImportError> {
    inspect_repository_with_progress(input, staging_dir, &|_, _, _| {})
}

pub fn inspect_repository_with_progress(
    input: &str,
    staging_dir: &Path,
    progress: ImportProgress<'_>,
) -> Result<PreparedRepository, ImportError> {
    progress("connecting", 0, None);
    let url = review_repository_url(input)?;
    fs::create_dir_all(staging_dir)?;
    let checkout = TempBuilder::new()
        .prefix("repository-")
        .tempdir_in(staging_dir)?;

    let limit_exceeded = Cell::new(false);
    let mut callbacks = RemoteCallbacks::new();
    callbacks.transfer_progress(|stats| {
        let (stage, completed, total) = transfer_step(
            stats.received_bytes() as u64,
            (
                stats.received_objects() as u64,
                stats.total_objects() as u64,
            ),
            (stats.indexed_deltas() as u64, stats.total_deltas() as u64),
        );
        progress(stage, completed, total);
        let within_limits =
            stats.received_bytes() <= MAX_RECEIVED_BYTES && stats.total_objects() <= MAX_OBJECTS;
        limit_exceeded.set(!within_limits);
        within_limits
    });
    let mut fetch = FetchOptions::new();
    fetch
        .remote_callbacks(callbacks)
        .proxy_options(ProxyOptions::new())
        .depth(1)
        .download_tags(AutotagOption::None)
        .follow_redirects(RemoteRedirect::None);
    let mut checkout_progress = git2::build::CheckoutBuilder::new();
    checkout_progress
        .progress(|_, current, total| progress("checkout", current as u64, Some(total as u64)));
    let cloned = RepoBuilder::new()
        .with_checkout(checkout_progress)
        .clone_local(CloneLocal::None)
        .fetch_options(fetch)
        .clone(url.as_str(), checkout.path());
    if limit_exceeded.get() {
        return Err(ImportError::TooLarge);
    }
    let repository = cloned.map_err(friendly_git_error)?;
    let commit = repository.head()?.peel_to_commit()?.id().to_string();
    if checkout.path().join(".gitmodules").exists() {
        return Err(ImportError::Submodules);
    }
    prepare_checkout(checkout, url, commit, progress)
}

/// Git announces how many objects are coming, but not their size. The share of
/// objects received tells how far the download is, so the total of the
/// `receiving` stage is only an estimate that keeps that share.
fn transfer_step(
    received_bytes: u64,
    (received, objects): (u64, u64),
    (applied, deltas): (u64, u64),
) -> (&'static str, u64, Option<u64>) {
    if received > 0 && received == objects && deltas > 0 {
        return ("extracting", applied, Some(deltas));
    }
    let estimate = u128::from(received_bytes) * u128::from(objects);
    let total = estimate
        .checked_div(u128::from(received))
        .and_then(|total| u64::try_from(total).ok());
    ("receiving", received_bytes, total)
}

/// Safely extracts a local legacy ZIP into app-owned temporary storage and
/// reviews its declarative `mod.yml`. The archive is never extracted beside
/// the source file or into a game installation.
pub fn inspect_legacy_archive_with_progress(
    input: &Path,
    staging_dir: &Path,
    progress: ImportProgress<'_>,
) -> Result<PreparedRepository, ImportError> {
    progress("reading-archive", 0, None);
    let path_metadata = fs::symlink_metadata(input)?;
    if path_metadata.file_type().is_symlink() {
        return Err(ImportError::InvalidArchiveFile);
    }
    let mut source = File::open(input)?;
    let metadata = source.metadata()?;
    if !metadata.is_file() {
        return Err(ImportError::InvalidArchiveFile);
    }
    if metadata.len() > MAX_ARCHIVE_BYTES {
        return Err(ImportError::ArchiveTooLarge);
    }
    let digest = hash_archive(&mut source)?;
    source.seek(SeekFrom::Start(0))?;
    fs::create_dir_all(staging_dir)?;
    let checkout = TempBuilder::new()
        .prefix("legacy-archive-")
        .tempdir_in(staging_dir)?;
    extract_legacy_archive(source, checkout.path(), progress)?;
    let url = Url::parse(&format!("https://archive.moogle.invalid/{digest}"))
        .map_err(|error| ImportError::InvalidUrl(error.to_string()))?;
    prepare_checkout(checkout, url, digest, progress)
}

fn prepare_checkout(
    checkout: TempDir,
    url: Url,
    commit: String,
    progress: ImportProgress<'_>,
) -> Result<PreparedRepository, ImportError> {
    progress("reviewing", 0, None);
    let manifest = read_manifest(checkout.path())?;
    let collection_games = validate_collection_scope(&manifest)?;
    let detected = if collection_games.is_none() {
        manifest
            .game
            .as_deref()
            .and_then(|game| map_game(game).ok())
    } else {
        None
    };
    let mut warnings = Vec::new();
    let dependencies = review_dependencies(manifest.dependencies.as_deref().unwrap_or_default());
    if !dependencies.is_empty() {
        warnings.push(
            "This mod declares dependencies. They will be reviewed and imported together after confirmation."
                .to_owned(),
        );
    }
    let (supported_games, importable_games, recipe_error) =
        if let Some(games) = collection_games.as_ref() {
            let mut importable = Vec::new();
            for game in games {
                match select_collection_game(manifest.clone(), game)
                    .and_then(|selected| selected.native_assets())
                {
                    Ok(_) => importable.push(game.clone()),
                    Err(error) => warnings.push(format!(
                        "Collection game {game} is not importable yet: {error}"
                    )),
                }
            }
            (games.clone(), importable, None)
        } else {
            let methods = manifest.unsupported_methods();
            if !methods.is_empty() {
                warnings.push(format!(
                    "Unsupported operations: {}",
                    methods.iter().cloned().collect::<Vec<_>>().join(", ")
                ));
            }
            warnings.extend(manifest.copy_blockers());
            let error = manifest.native_assets().err();
            (Vec::new(), Vec::new(), error)
        };
    if let Some(error) = &recipe_error {
        warnings.push(format!("This recipe is not importable yet: {error}"));
    }
    let disabled_optional_assets = manifest
        .assets
        .iter()
        .filter(|asset| asset.applies_to_pc() && asset.collection_optional)
        .count();
    if disabled_optional_assets > 0 {
        warnings.push(format!(
            "{disabled_optional_assets} optional collection asset(s) remain disabled by default."
        ));
    }
    if manifest
        .target_paths()
        .iter()
        .any(|target| privileged_target(target))
    {
        warnings.push("Incluye scripts o binarios. Se importan solo como contenido inerte; no se ejecutan ni se instalan automáticamente.".to_owned());
    }
    let (scripts, scripts_truncated) = script_review::inspect(checkout.path(), &manifest)?;
    let token = format!(
        "{:x}",
        Sha256::digest(checkout.path().to_string_lossy().as_bytes())
    );
    let files = manifest
        .target_paths()
        .into_iter()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let can_import = if collection_games.is_some() {
        !importable_games.is_empty()
    } else {
        recipe_error.is_none()
    };
    let (icon, previews, declared_logo_loaded) =
        presentation::review_artwork(checkout.path(), manifest.logo.as_deref());
    if manifest.logo.is_some() && !declared_logo_loaded {
        warnings.push(
            "The declared logo could not be read as a supported bounded raster; a conventional icon is used when available."
                .to_owned(),
        );
    }
    let review = RepositoryReview {
        token,
        title: manifest.title,
        author: manifest
            .original_author
            .map(|text| text.chars().take(512).collect()),
        description: manifest
            .description
            .map(|text| text.chars().take(16_384).collect()),
        icon,
        previews,
        declared_game: manifest.game,
        detected_game: detected.map(|(game, _)| game.to_owned()),
        is_collection: collection_games.is_some(),
        supported_games,
        importable_games,
        disabled_optional_assets,
        commit: commit.clone(),
        warnings,
        dependencies,
        can_import,
        scripts,
        scripts_truncated,
        files,
    };
    Ok(PreparedRepository {
        checkout,
        url,
        commit,
        review,
    })
}

fn hash_archive(file: &mut File) -> Result<String, ImportError> {
    let mut hasher = Sha256::new();
    let mut total = 0_u64;
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        total = total
            .checked_add(read as u64)
            .ok_or(ImportError::ArchiveTooLarge)?;
        if total > MAX_ARCHIVE_BYTES {
            return Err(ImportError::ArchiveTooLarge);
        }
        hasher.update(&buffer[..read]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

fn normalized_archive_name(name: &str) -> Result<String, ImportError> {
    if name.is_empty() || name.contains(['\\', '\0']) {
        return Err(ImportError::UnsafeArchiveEntry(name.to_owned()));
    }
    let name_without_directory_marker = name.strip_suffix('/').unwrap_or(name);
    if name_without_directory_marker.is_empty()
        || name_without_directory_marker.starts_with('/')
        || name_without_directory_marker.contains("//")
    {
        return Err(ImportError::UnsafeArchiveEntry(name.to_owned()));
    }
    let mut parts = Vec::new();
    for component in Path::new(name_without_directory_marker).components() {
        match component {
            Component::Normal(part) => {
                let part = part
                    .to_str()
                    .ok_or_else(|| ImportError::UnsafeArchiveEntry(name.to_owned()))?;
                if unsafe_windows_archive_component(part) {
                    return Err(ImportError::UnsafeArchiveEntry(name.to_owned()));
                }
                parts.push(part);
            }
            _ => return Err(ImportError::UnsafeArchiveEntry(name.to_owned())),
        }
    }
    if parts.is_empty() {
        return Err(ImportError::UnsafeArchiveEntry(name.to_owned()));
    }
    Ok(parts.join("/"))
}

fn unsafe_windows_archive_component(part: &str) -> bool {
    if part.is_empty()
        || part == "."
        || part == ".."
        || part.ends_with(['.', ' '])
        || part.chars().any(|character| {
            character < ' ' || matches!(character, '<' | '>' | ':' | '"' | '|' | '?' | '*')
        })
    {
        return true;
    }
    let stem = part.split('.').next().unwrap_or(part).to_ascii_uppercase();
    matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || stem.strip_prefix("COM").is_some_and(|suffix| {
            matches!(suffix, "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9")
        })
        || stem.strip_prefix("LPT").is_some_and(|suffix| {
            matches!(suffix, "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9")
        })
}

fn supported_archive_mode(mode: Option<u32>, directory: bool) -> bool {
    let Some(kind) = mode.map(|value| value & 0o170000) else {
        return true;
    };
    kind == 0 || (directory && kind == 0o040000) || (!directory && kind == 0o100000)
}

fn extract_legacy_archive(
    input: File,
    destination: &Path,
    progress: ImportProgress<'_>,
) -> Result<(), ImportError> {
    let mut archive = zip::ZipArchive::new(input)?;
    if archive.is_empty() || archive.len() > MAX_ARCHIVE_ENTRIES {
        return Err(ImportError::TooLarge);
    }

    let mut names = Vec::with_capacity(archive.len());
    let mut unique = BTreeSet::new();
    let mut manifests = Vec::new();
    let mut total_size = 0_u64;
    for index in 0..archive.len() {
        let entry = archive.by_index(index)?;
        let name = normalized_archive_name(entry.name())?;
        let folded = name.to_lowercase();
        if !unique.insert(folded.clone()) {
            return Err(ImportError::ArchivePathCollision(name));
        }
        if entry.encrypted()
            || !matches!(
                entry.compression(),
                zip::CompressionMethod::Stored | zip::CompressionMethod::Deflated
            )
            || !supported_archive_mode(entry.unix_mode(), entry.is_dir())
        {
            return Err(ImportError::UnsafeArchiveEntry(name));
        }
        if entry.size() > MAX_SOURCE_BYTES
            || entry.size()
                > entry
                    .compressed_size()
                    .saturating_mul(MAX_COMPRESSION_RATIO)
                    .saturating_add(COMPRESSION_RATIO_GRACE)
        {
            return Err(ImportError::TooLarge);
        }
        total_size = total_size
            .checked_add(entry.size())
            .ok_or(ImportError::TooLarge)?;
        if total_size > MAX_TOTAL_BYTES {
            return Err(ImportError::TooLarge);
        }
        if !entry.is_dir()
            && name
                .rsplit('/')
                .next()
                .is_some_and(|part| part.eq_ignore_ascii_case("mod.yml"))
        {
            manifests.push(name.clone());
        }
        names.push((name, entry.is_dir()));
    }

    if manifests.len() != 1 {
        return Err(ImportError::InvalidArchiveLayout);
    }
    let manifest = &manifests[0];
    let (prefix, manifest_name) = manifest.rsplit_once('/').unwrap_or(("", manifest));
    if (!prefix.is_empty() && prefix.contains('/'))
        || (!prefix.is_empty()
            && !names
                .iter()
                .all(|(name, _)| name == prefix || name.starts_with(&format!("{prefix}/"))))
        || !manifest_name.eq_ignore_ascii_case("mod.yml")
    {
        return Err(ImportError::InvalidArchiveLayout);
    }

    progress("extracting", 0, Some(archive.len() as u64));
    for (index, (name, directory)) in names.into_iter().enumerate() {
        let relative = if prefix.is_empty() {
            name.as_str()
        } else if name == prefix {
            ""
        } else {
            name.strip_prefix(&format!("{prefix}/"))
                .ok_or(ImportError::InvalidArchiveLayout)?
        };
        if relative.is_empty() {
            progress("extracting", index as u64 + 1, Some(archive.len() as u64));
            continue;
        }
        let relative = if relative.eq_ignore_ascii_case("mod.yml") {
            "mod.yml"
        } else {
            relative
        };
        let output = destination.join(relative.replace('/', std::path::MAIN_SEPARATOR_STR));
        if directory {
            fs::create_dir_all(&output)?;
        } else {
            if let Some(parent) = output.parent() {
                fs::create_dir_all(parent)?;
            }
            let mut entry = archive.by_index(index)?;
            let expected = entry.size();
            let mut file = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&output)?;
            let written = io::copy(
                &mut entry.by_ref().take(expected.saturating_add(1)),
                &mut file,
            )?;
            if written != expected {
                return Err(ImportError::UnsafeArchiveEntry(name));
            }
            file.sync_all()?;
        }
        progress("extracting", index as u64 + 1, Some(archive.len() as u64));
    }
    Ok(())
}

fn review_dependencies(dependencies: &[LegacyDependency]) -> Vec<RepositoryDependencyReview> {
    dependencies
        .iter()
        .map(|dependency| RepositoryDependencyReview {
            name: dependency.name.clone(),
            url: format!("https://github.com/{}", dependency.name),
        })
        .collect()
}

fn friendly_git_error(error: git2::Error) -> ImportError {
    if matches!(
        error.code(),
        git2::ErrorCode::Auth | git2::ErrorCode::NotFound
    ) || ["status code: 401", "status code: 403", "status code: 404"]
        .iter()
        .any(|status| error.message().contains(status))
    {
        ImportError::RepositoryUnavailable
    } else {
        ImportError::Git(error)
    }
}

fn review_repository_url(input: &str) -> Result<Url, ImportError> {
    let mut url = Url::parse(input).map_err(|error| ImportError::InvalidUrl(error.to_string()))?;
    if url.scheme() != "https"
        || !url.username().is_empty()
        || url.password().is_some()
        || url.port_or_known_default() != Some(443)
    {
        return Err(ImportError::UnsafeUrl);
    }
    let host = url.host_str().ok_or(ImportError::UnsafeUrl)?;
    if host.eq_ignore_ascii_case("localhost") || host.to_ascii_lowercase().ends_with(".localhost") {
        return Err(ImportError::UnsafeHost);
    }
    let addresses = (host, 443)
        .to_socket_addrs()
        .map_err(|error| ImportError::Dns(error.to_string()))?
        .map(|address| address.ip())
        .collect::<BTreeSet<_>>();
    if addresses.is_empty() || addresses.iter().any(|address| !is_public_ip(*address)) {
        return Err(ImportError::UnsafeHost);
    }
    url.set_query(None);
    url.set_fragment(None);
    Ok(url)
}

fn translate_checkout(
    root: &Path,
    url: &Url,
    commit: &str,
    packages_dir: &Path,
    selected_game: Option<&str>,
) -> Result<RepositoryImport, ImportError> {
    translate_checkout_observed(
        root,
        url,
        commit,
        packages_dir,
        selected_game,
        &|_, _, _| {},
    )
}

fn translate_checkout_observed(
    root: &Path,
    url: &Url,
    commit: &str,
    packages_dir: &Path,
    selected_game: Option<&str>,
    progress: ImportProgress<'_>,
) -> Result<RepositoryImport, ImportError> {
    let manifest = read_manifest(root)?;
    let (game, edition) = resolve_manifest_game(&manifest, selected_game)?;
    let manifest = select_collection_game(manifest, game)?;
    let root = root.canonicalize()?;
    translate_manifest_observed(
        &root,
        url,
        commit,
        packages_dir,
        manifest,
        game,
        edition,
        progress,
    )
}

fn read_manifest(root: &Path) -> Result<LegacyManifest, ImportError> {
    let manifest_path = root.join("mod.yml");
    let metadata = fs::symlink_metadata(&manifest_path).map_err(|error| {
        if error.kind() == io::ErrorKind::NotFound {
            ImportError::MissingManifest
        } else {
            ImportError::Io(error)
        }
    })?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(ImportError::UnsupportedFile("mod.yml".to_owned()));
    }
    if metadata.len() > MAX_MANIFEST_BYTES {
        return Err(ImportError::ManifestTooLarge);
    }
    let mut manifest_bytes = Vec::new();
    File::open(&manifest_path)?
        .take(MAX_MANIFEST_BYTES + 1)
        .read_to_end(&mut manifest_bytes)?;
    if manifest_bytes.len() as u64 > MAX_MANIFEST_BYTES {
        return Err(ImportError::ManifestTooLarge);
    }
    let manifest = manifest::parse(&manifest_bytes)?;
    validate_text("title", &manifest.title)?;
    if manifest.assets.is_empty() || manifest.assets.len() > MAX_ASSETS {
        return Err(ImportError::TooLarge);
    }
    Ok(manifest)
}

#[allow(clippy::too_many_arguments)]
fn translate_manifest_observed(
    root: &Path,
    url: &Url,
    commit: &str,
    packages_dir: &Path,
    manifest: LegacyManifest,
    game: &str,
    edition: &str,
    progress: ImportProgress<'_>,
) -> Result<RepositoryImport, ImportError> {
    // Validate the entire recipe before hashing or creating any archive. Never
    // silently import just the copy portion of a mixed-method mod.
    let declared_logo = manifest.logo.clone();
    let mut assets = manifest.native_assets()?;
    let repository_id = scoped_repository_id(url, game);
    let dependencies = translate_dependencies(
        manifest.dependencies.as_deref().unwrap_or_default(),
        game,
        &repository_id,
    )?;

    fn read_bdscript_source(root: &Path, source: &str) -> Result<Vec<u8>, ImportError> {
        safe_virtual_path(source)?;
        let canonical_root = root.canonicalize()?;
        let mut path = canonical_root.clone();
        for component in source.split('/') {
            path.push(component);
            let metadata = fs::symlink_metadata(&path)
                .map_err(|_| ImportError::MissingSource(source.to_owned()))?;
            if metadata.file_type().is_symlink() {
                return Err(ImportError::UnsupportedFile(source.to_owned()));
            }
        }
        let metadata = fs::metadata(&path)?;
        if !metadata.is_file() || !path.canonicalize()?.starts_with(&canonical_root) {
            return Err(ImportError::UnsafePath(source.to_owned()));
        }
        let limit = moogle_formats_kh2_bdscript::MAX_SOURCE_BYTES as u64;
        let mut bytes = Vec::new();
        File::open(path)?.take(limit + 1).read_to_end(&mut bytes)?;
        if bytes.len() as u64 > limit {
            return Err(ImportError::TooLarge);
        }
        Ok(bytes)
    }

    fn read_image_source(root: &Path, source: &str) -> Result<Vec<u8>, ImportError> {
        safe_virtual_path(source)?;
        let canonical_root = root.canonicalize()?;
        let mut path = canonical_root.clone();
        for component in source.split('/') {
            path.push(component);
            let metadata = fs::symlink_metadata(&path)
                .map_err(|_| ImportError::MissingSource(source.to_owned()))?;
            if metadata.file_type().is_symlink() {
                return Err(ImportError::UnsupportedFile(source.to_owned()));
            }
        }
        let metadata = fs::metadata(&path)?;
        if !metadata.is_file() || !path.canonicalize()?.starts_with(&canonical_root) {
            return Err(ImportError::UnsafePath(source.to_owned()));
        }
        let limit = moogle_formats_kh2_image::MAX_SOURCE_BYTES as u64;
        let mut bytes = Vec::new();
        File::open(path)?.take(limit + 1).read_to_end(&mut bytes)?;
        if bytes.len() as u64 > limit {
            return Err(ImportError::TooLarge);
        }
        Ok(bytes)
    }

    fn compile_generated_sources(
        action: &mut NativeAction,
        root: &Path,
        generated: &mut BTreeMap<String, Vec<u8>>,
        next_id: &mut usize,
    ) -> Result<(), ImportError> {
        match action {
            NativeAction::BdScript(source) => {
                let main = read_bdscript_source(root, source)?;
                let compiled = moogle_formats_kh2_bdscript::compile_bdscript(
                    source,
                    &main,
                    |include| {
                        read_bdscript_source(root, include).map_err(|error| error.to_string())
                    },
                    &|| false,
                )?;
                let key = format!("\0bdscript:{:08}", *next_id);
                *next_id += 1;
                generated.insert(key.clone(), compiled);
                *action = NativeAction::Copy(key);
            }
            NativeAction::Imgd(source) => {
                let input = read_image_source(root, &source.path)?;
                let compiled = moogle_formats_kh2_image::compile_imgd(&input, source.swizzled)?;
                let key = format!("\0imgd:{:08}", *next_id);
                *next_id += 1;
                generated.insert(key.clone(), compiled);
                *action = NativeAction::Copy(key);
            }
            NativeAction::Fac(image_sources) => {
                let images = image_sources
                    .iter()
                    .map(|source| {
                        let input = read_image_source(root, &source.path)?;
                        moogle_formats_kh2_image::compile_imgd(&input, source.swizzled)
                            .map_err(ImportError::from)
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                let compiled = moogle_formats_kh2_image::compile_fac(&images)?;
                let key = format!("\0fac:{:08}", *next_id);
                *next_id += 1;
                generated.insert(key.clone(), compiled);
                *action = NativeAction::Copy(key);
            }
            NativeAction::Imgz(images) => {
                for indexed in images {
                    let input = read_image_source(root, &indexed.image.path)?;
                    let compiled =
                        moogle_formats_kh2_image::compile_imgd(&input, indexed.image.swizzled)?;
                    let key = format!("\0imgz:{:08}", *next_id);
                    *next_id += 1;
                    generated.insert(key.clone(), compiled);
                    indexed.image.path = key;
                    indexed.image.swizzled = false;
                }
            }
            NativeAction::Archive(tree) | NativeAction::BbsArc(tree) => {
                for entry in &mut tree.entries {
                    compile_generated_sources(&mut entry.action, root, generated, next_id)?;
                }
            }
            NativeAction::Copy(_)
            | NativeAction::CopyOriginal(_)
            | NativeAction::ListPatch { .. }
            | NativeAction::RootListPatch { .. }
            | NativeAction::MessagePatch { .. }
            | NativeAction::SpawnPoint { .. }
            | NativeAction::AreaDataScript { .. }
            | NativeAction::SynthesisPatch { .. }
            | NativeAction::Kh1ArdResource { .. } => {}
        }
        Ok(())
    }

    let mut generated = BTreeMap::new();
    let mut next_generated_id = 0;
    for asset in &mut assets {
        compile_generated_sources(
            &mut asset.action,
            root,
            &mut generated,
            &mut next_generated_id,
        )?;
    }
    fn collect_sources(action: &NativeAction, output: &mut BTreeSet<String>) {
        match action {
            NativeAction::Copy(path) => {
                output.insert(path.clone());
            }
            NativeAction::CopyOriginal(_) => {}
            NativeAction::BdScript(_) => {
                unreachable!("generated actions are compiled before source collection")
            }
            NativeAction::Imgd(_) | NativeAction::Fac(_) => {
                unreachable!("image actions are compiled before source collection")
            }
            NativeAction::Imgz(images) => {
                output.extend(images.iter().map(|source| source.image.path.clone()));
            }
            NativeAction::ListPatch { source, .. } => {
                output.insert(source.clone());
            }
            NativeAction::RootListPatch { sources, .. } => {
                output.extend(sources.iter().cloned());
            }
            NativeAction::MessagePatch { source, .. } => {
                output.insert(source.clone());
            }
            NativeAction::SpawnPoint { source } => {
                output.insert(source.clone());
            }
            NativeAction::AreaDataScript { sources } => {
                output.extend(sources.iter().cloned());
            }
            NativeAction::SynthesisPatch { sources, .. } => {
                output.extend(sources.iter().cloned());
            }
            NativeAction::Kh1ArdResource { sources } => {
                output.extend(sources.iter().cloned());
            }
            NativeAction::Archive(tree) | NativeAction::BbsArc(tree) => {
                for entry in &tree.entries {
                    collect_sources(&entry.action, output);
                }
            }
        }
    }
    let mut declared_sources = BTreeSet::new();
    for asset in &assets {
        collect_sources(&asset.action, &mut declared_sources);
    }
    progress("hashing", 0, Some(declared_sources.len() as u64));
    let mut sources = BTreeMap::<String, SourceInfo>::new();
    let mut casefolded = BTreeSet::new();
    let mut total_size = 0_u64;
    for (key, bytes) in generated {
        total_size = total_size
            .checked_add(bytes.len() as u64)
            .ok_or(ImportError::TooLarge)?;
        if total_size > MAX_TOTAL_BYTES {
            return Err(ImportError::TooLarge);
        }
        let package_path = format!("content/source/{:08}.bin", sources.len());
        let size = bytes.len() as u64;
        let sha256 = format!("{:x}", Sha256::digest(&bytes));
        casefolded.insert(key.to_ascii_lowercase());
        sources.insert(
            key,
            SourceInfo {
                data: SourceData::Generated(bytes),
                package_path,
                size,
                sha256,
            },
        );
    }
    for source in &declared_sources {
        if sources.contains_key(source) {
            continue;
        }
        safe_virtual_path(source)?;
        if !casefolded.insert(source.to_ascii_lowercase()) {
            return Err(ImportError::UnsafePath(source.clone()));
        }
        let path = root.join(source.replace('/', std::path::MAIN_SEPARATOR_STR));
        let file_metadata =
            fs::symlink_metadata(&path).map_err(|_| ImportError::MissingSource(source.clone()))?;
        if file_metadata.file_type().is_symlink() || !file_metadata.is_file() {
            return Err(ImportError::UnsupportedFile(source.clone()));
        }
        let canonical = path.canonicalize()?;
        if !canonical.starts_with(root) {
            return Err(ImportError::UnsafePath(source.clone()));
        }
        if file_metadata.len() > MAX_SOURCE_BYTES {
            return Err(ImportError::TooLarge);
        }
        total_size = total_size
            .checked_add(file_metadata.len())
            .ok_or(ImportError::TooLarge)?;
        if total_size > MAX_TOTAL_BYTES {
            return Err(ImportError::TooLarge);
        }
        let sha256 = hash_file(&canonical, source)?;
        progress(
            "hashing",
            sources.len() as u64 + 1,
            Some(declared_sources.len() as u64),
        );
        let package_path = format!("content/source/{:08}.bin", sources.len());
        sources.insert(
            source.clone(),
            SourceInfo {
                data: SourceData::Repository(source.clone()),
                package_path,
                size: file_metadata.len(),
                sha256,
            },
        );
    }

    fn list_patch_table(kind: &NativeListPatchKind) -> &'static str {
        match kind {
            NativeListPatchKind::Treasure => "kh2_treasure",
            NativeListPatchKind::Command => "kh2_command",
            NativeListPatchKind::Skeleton => "kh2_skeleton",
            NativeListPatchKind::ObjectEntry => "kh2_object_entry",
            NativeListPatchKind::LocalSet => "kh2_local_set",
            NativeListPatchKind::Item => "kh2_item",
            NativeListPatchKind::Shop => "kh2_shop",
            NativeListPatchKind::Libretto => "kh2_libretto",
            NativeListPatchKind::Selection => "kh2_selection",
            NativeListPatchKind::FormLevel => "kh2_form_level",
            NativeListPatchKind::LevelParams => "kh2_level_params",
            NativeListPatchKind::LevelUp => "kh2_level_up",
            NativeListPatchKind::Bonus => "kh2_bonus",
            NativeListPatchKind::Prize => "kh2_prize",
            NativeListPatchKind::BattleLevel => "kh2_battle_level",
            NativeListPatchKind::Magic => "kh2_magic",
            NativeListPatchKind::Limit => "kh2_limit",
            NativeListPatchKind::Voice => "kh2_voice",
            NativeListPatchKind::EnemyParams => "kh2_enemy_params",
            NativeListPatchKind::SystemParams => "kh2_system_params",
            NativeListPatchKind::AttackParams => "kh2_attack_params",
            NativeListPatchKind::SoundInfo => "kh2_sound_info",
            NativeListPatchKind::Went => "kh2_went",
            NativeListPatchKind::Member => "kh2_member",
            NativeListPatchKind::AreaInfo => "kh2_area_info",
            NativeListPatchKind::Place => "kh2_place",
            NativeListPatchKind::Fmab => "kh2_fmab",
            NativeListPatchKind::PartyParams => "kh2_party_params",
            NativeListPatchKind::PlayerParams => "kh2_player_params",
            NativeListPatchKind::Jigsaw => "kh2_jigsaw",
        }
    }

    fn archive_recipe(
        action: &NativeAction,
        sources: &BTreeMap<String, SourceInfo>,
    ) -> PackageArchiveRecipe {
        if let NativeAction::Imgz(images) = action {
            return PackageArchiveRecipe {
                format: "imgz",
                entries: images
                    .iter()
                    .map(|image| {
                        let source = &sources[&image.image.path];
                        PackageArchiveEntry {
                            selector: PackageArchiveSelector::Position {
                                position: image.index,
                            },
                            action: PackageArchiveAction::Replace {
                                source: source.package_path.clone(),
                                size: source.size,
                                sha256: source.sha256.clone(),
                            },
                        }
                    })
                    .collect(),
            };
        }
        let (format, tree) = match action {
            NativeAction::Archive(tree) => (
                match tree.motionset_type {
                    None | Some(LegacyMotionsetType::Default) => "bar_v1",
                    Some(LegacyMotionsetType::Player) => "bar_v1_player",
                    Some(LegacyMotionsetType::Raw) => "bar_v1_raw",
                },
                tree,
            ),
            NativeAction::BbsArc(tree) => ("bbs_arc", tree),
            _ => unreachable!("archive_recipe receives only archive or IMGZ actions"),
        };
        PackageArchiveRecipe {
            format,
            entries: tree
                .entries
                .iter()
                .map(|entry| PackageArchiveEntry {
                    selector: match &entry.selector {
                        NativeSelector::Position(position) => PackageArchiveSelector::Position {
                            position: *position,
                        },
                        NativeSelector::Named { kind, name } => PackageArchiveSelector::Named {
                            kind: *kind,
                            name: name.clone(),
                        },
                        NativeSelector::Name(name) => {
                            PackageArchiveSelector::Name { name: name.clone() }
                        }
                    },
                    action: match &entry.action {
                        NativeAction::Copy(path) => {
                            let source = &sources[path];
                            PackageArchiveAction::Replace {
                                source: source.package_path.clone(),
                                size: source.size,
                                sha256: source.sha256.clone(),
                            }
                        }
                        NativeAction::CopyOriginal(path) => PackageArchiveAction::CopyOriginal {
                            source: PackageTarget {
                                path: path.clone(),
                                partition: None,
                            },
                        },
                        NativeAction::ListPatch { kind, source } => {
                            let source = &sources[source];
                            PackageArchiveAction::ListPatch {
                                table: list_patch_table(kind),
                                source: source.package_path.clone(),
                                size: source.size,
                                sha256: source.sha256.clone(),
                            }
                        }
                        NativeAction::MessagePatch { language, source } => {
                            let source = &sources[source];
                            PackageArchiveAction::MessagePatch {
                                format: "kh2_system",
                                language: match language {
                                    NativeMessageLanguage::En => "en",
                                    NativeMessageLanguage::Fr => "fr",
                                    NativeMessageLanguage::Gr => "gr",
                                    NativeMessageLanguage::It => "it",
                                    NativeMessageLanguage::Sp => "sp",
                                    NativeMessageLanguage::Jp => "jp",
                                },
                                source: source.package_path.clone(),
                                size: source.size,
                                sha256: source.sha256.clone(),
                            }
                        }
                        NativeAction::SpawnPoint { source } => {
                            let source = &sources[source];
                            PackageArchiveAction::SpawnPoint {
                                source: source.package_path.clone(),
                                size: source.size,
                                sha256: source.sha256.clone(),
                            }
                        }
                        NativeAction::AreaDataScript {
                            sources: script_sources,
                        } => PackageArchiveAction::AreaDataScript {
                            sources: script_sources
                                .iter()
                                .map(|path| {
                                    let source = &sources[path];
                                    PackageArchiveContent {
                                        source: source.package_path.clone(),
                                        size: source.size,
                                        sha256: source.sha256.clone(),
                                    }
                                })
                                .collect(),
                        },
                        NativeAction::SynthesisPatch {
                            kind,
                            sources: patch_sources,
                        } => PackageArchiveAction::SynthesisPatch {
                            format: match kind {
                                NativeSynthesisPatchKind::Recipe => "recipe",
                                NativeSynthesisPatchKind::Condition => "condition",
                                NativeSynthesisPatchKind::Level => "level",
                            },
                            sources: patch_sources
                                .iter()
                                .map(|path| {
                                    let source = &sources[path];
                                    PackageArchiveContent {
                                        source: source.package_path.clone(),
                                        size: source.size,
                                        sha256: source.sha256.clone(),
                                    }
                                })
                                .collect(),
                        },
                        NativeAction::Archive(_)
                        | NativeAction::BbsArc(_)
                        | NativeAction::Imgz(_) => PackageArchiveAction::Transform {
                            recipe: Box::new(archive_recipe(&entry.action, sources)),
                        },
                        NativeAction::Kh1ArdResource { .. } => {
                            unreachable!("KH1 ARD resource patches are valid only at the root")
                        }
                        NativeAction::RootListPatch { .. } => {
                            unreachable!("root list patches are valid only at the root")
                        }
                        NativeAction::BdScript(_) => {
                            unreachable!("generated actions are compiled before recipe creation")
                        }
                        NativeAction::Imgd(_) | NativeAction::Fac(_) => {
                            unreachable!("image actions are compiled before recipe creation")
                        }
                    },
                })
                .collect(),
        }
    }
    let structured = assets.iter().any(|asset| {
        asset.package.is_some()
            || matches!(
                asset.action,
                NativeAction::Archive(_)
                    | NativeAction::BbsArc(_)
                    | NativeAction::Imgz(_)
                    | NativeAction::ListPatch { .. }
                    | NativeAction::RootListPatch { .. }
                    | NativeAction::MessagePatch { .. }
                    | NativeAction::SpawnPoint { .. }
                    | NativeAction::AreaDataScript { .. }
                    | NativeAction::SynthesisPatch { .. }
                    | NativeAction::Kh1ArdResource { .. }
                    | NativeAction::BdScript(_)
                    | NativeAction::Imgd(_)
                    | NativeAction::Fac(_)
                    | NativeAction::CopyOriginal(_)
            )
    });
    let translated_operations = assets
        .iter()
        .map(|asset| {
            let operation = match &asset.action {
                NativeAction::Copy(path) => {
                    let source = &sources[path];
                    PackageOperation::Replace {
                        target: PackageTarget {
                            path: asset.target.clone(),
                            partition: asset.package.clone(),
                        },
                        source: source.package_path.clone(),
                        size: source.size,
                        sha256: source.sha256.clone(),
                        if_target_exists: asset.target_is_optional,
                    }
                }
                NativeAction::CopyOriginal(path) => PackageOperation::CopyOriginal {
                    target: PackageTarget {
                        path: asset.target.clone(),
                        partition: asset.package.clone(),
                    },
                    source: PackageTarget {
                        path: path.clone(),
                        partition: None,
                    },
                    if_target_exists: asset.target_is_optional,
                },
                NativeAction::Archive(_) | NativeAction::BbsArc(_) | NativeAction::Imgz(_) => {
                    PackageOperation::Transform {
                        target: PackageTarget {
                            path: asset.target.clone(),
                            partition: asset.package.clone(),
                        },
                        recipe: archive_recipe(&asset.action, &sources),
                        if_target_exists: asset.target_is_optional,
                    }
                }
                NativeAction::ListPatch { kind, source } => {
                    let source = &sources[source];
                    PackageOperation::ListPatch {
                        target: PackageTarget {
                            path: asset.target.clone(),
                            partition: asset.package.clone(),
                        },
                        table: list_patch_table(kind),
                        source: source.package_path.clone(),
                        size: source.size,
                        sha256: source.sha256.clone(),
                        if_target_exists: asset.target_is_optional,
                    }
                }
                NativeAction::RootListPatch {
                    kind,
                    sources: patch_sources,
                } => PackageOperation::ListPatchSet {
                    target: PackageTarget {
                        path: asset.target.clone(),
                        partition: asset.package.clone(),
                    },
                    table: list_patch_table(kind),
                    sources: patch_sources
                        .iter()
                        .map(|path| {
                            let source = &sources[path];
                            PackageArchiveContent {
                                source: source.package_path.clone(),
                                size: source.size,
                                sha256: source.sha256.clone(),
                            }
                        })
                        .collect(),
                    if_target_exists: asset.target_is_optional,
                },
                NativeAction::BdScript(_) => {
                    unreachable!("generated actions are compiled before operation creation")
                }
                NativeAction::Imgd(_) | NativeAction::Fac(_) => {
                    unreachable!("image actions are compiled before operation creation")
                }
                NativeAction::Kh1ArdResource {
                    sources: patch_sources,
                } => PackageOperation::ListPatchSet {
                    target: PackageTarget {
                        path: asset.target.clone(),
                        partition: asset.package.clone(),
                    },
                    table: "kh1_ard_resource",
                    sources: patch_sources
                        .iter()
                        .map(|path| {
                            let source = &sources[path];
                            PackageArchiveContent {
                                source: source.package_path.clone(),
                                size: source.size,
                                sha256: source.sha256.clone(),
                            }
                        })
                        .collect(),
                    if_target_exists: asset.target_is_optional,
                },
                NativeAction::SynthesisPatch {
                    kind,
                    sources: patch_sources,
                } => PackageOperation::ListPatchSet {
                    target: PackageTarget {
                        path: asset.target.clone(),
                        partition: asset.package.clone(),
                    },
                    table: match kind {
                        NativeSynthesisPatchKind::Recipe => "kh2_synthesis_recipe",
                        NativeSynthesisPatchKind::Condition => "kh2_synthesis_condition",
                        NativeSynthesisPatchKind::Level => "kh2_synthesis_level",
                    },
                    sources: patch_sources
                        .iter()
                        .map(|path| {
                            let source = &sources[path];
                            PackageArchiveContent {
                                source: source.package_path.clone(),
                                size: source.size,
                                sha256: source.sha256.clone(),
                            }
                        })
                        .collect(),
                    if_target_exists: asset.target_is_optional,
                },
                NativeAction::MessagePatch { .. }
                | NativeAction::SpawnPoint { .. }
                | NativeAction::AreaDataScript { .. } => {
                    unreachable!("structured patches are valid only inside archive recipes")
                }
            };
            (
                asset.option_id.clone(),
                asset.option_name.clone(),
                operation,
            )
        })
        .collect::<Vec<_>>();
    let mut operations = Vec::new();
    let mut optional = BTreeMap::<String, (String, Vec<PackageOperation>)>::new();
    for (option_id, option_name, operation) in translated_operations {
        if let Some(option_id) = option_id {
            let option_name = option_name.expect("optional assets always have a label");
            optional
                .entry(option_id)
                .or_insert_with(|| (option_name, Vec::new()))
                .1
                .push(operation);
        } else {
            operations.push(operation);
        }
    }
    let optional_groups = optional
        .into_iter()
        .map(|(id, (name, operations))| PackageOptionalGroup {
            id,
            name,
            operations,
        })
        .collect::<Vec<_>>();
    let short_commit = &commit[..commit.len().min(12)];
    let package_manifest = PackageManifest {
        format_version: if assets
            .iter()
            .any(|asset| native_action_contains_original_copy(&asset.action))
        {
            4
        } else if !optional_groups.is_empty() {
            3
        } else if structured {
            2
        } else {
            1
        },
        id: repository_id.clone(),
        name: manifest.title,
        version: format!("0.0.0+git.{short_commit}"),
        authors: vec![
            manifest
                .original_author
                .filter(|value| !value.trim().is_empty())
                .unwrap_or_else(|| "Autor del repositorio".to_owned()),
        ],
        description: Some(format!(
            "{}\nOrigen: {} @ {}. Juego {} ({}).",
            manifest.description.unwrap_or_default(),
            url,
            commit,
            game,
            if manifest
                .game
                .as_deref()
                .and_then(|value| map_game(value).ok())
                .is_some()
            {
                "declarado en mod.yml"
            } else {
                "seleccionado por el usuario"
            }
        )),
        dependencies,
        variants: vec![PackageVariant {
            id: format!("{game}-repository-recipe"),
            games: vec![game.to_owned()],
            editions: vec![edition.to_owned()],
            operations,
            optional_groups,
        }],
    };
    let toml = toml::to_string(&package_manifest)?;
    if toml.len() as u64 > MAX_MANIFEST_BYTES {
        return Err(ImportError::ManifestTooLarge);
    }
    // Recipe revision: older archives omitted multi destinations or newer
    // typed structured patches. Do not reuse them; identity/version stays
    // stable so profile selections are preserved.
    let output = packages_dir.join(format!("{repository_id}-{short_commit}-recipe50.khmod"));
    let reused = if output.exists() {
        true
    } else {
        let count = sources.len() as u64;
        let completed = Cell::new(0);
        progress("packing", 0, Some(count));
        write_package(
            root,
            &toml,
            sources.values().inspect(|_| {
                progress("packing", completed.get(), Some(count));
                completed.set(completed.get() + 1);
            }),
            declared_logo.as_deref(),
            packages_dir,
            &output,
        )?;
        progress("packing", count, Some(count));
        false
    };
    let package_size = fs::metadata(&output)?.len();
    progress("hashing-package", 0, None);
    let package_sha256 = hash_file(&output, output.to_string_lossy().as_ref())?;
    Ok(RepositoryImport {
        package_path: output,
        commit: commit.to_owned(),
        package_sha256,
        package_size,
        reused,
    })
}

fn write_package<'a>(
    root: &Path,
    manifest: &str,
    sources: impl Iterator<Item = &'a SourceInfo>,
    declared_logo: Option<&str>,
    directory: &Path,
    output: &Path,
) -> Result<(), ImportError> {
    let temporary = NamedTempFile::new_in(directory)?;
    let mut archive = zip::ZipWriter::new(temporary);
    let options = SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .unix_permissions(0o644);
    archive.start_file("khmod.toml", options)?;
    archive.write_all(manifest.as_bytes())?;
    for source in sources {
        archive.start_file(&source.package_path, options)?;
        match &source.data {
            SourceData::Repository(repository_path) => {
                let mut file = File::open(
                    root.join(repository_path.replace('/', std::path::MAIN_SEPARATOR_STR)),
                )?;
                io::copy(&mut file, &mut archive)?;
            }
            SourceData::Generated(bytes) => archive.write_all(bytes)?,
        }
    }
    for (name, bytes) in presentation::read_media(root, declared_logo).files {
        archive.start_file(name, options)?;
        archive.write_all(&bytes)?;
    }
    let temporary = archive.finish()?;
    temporary.as_file().sync_all()?;
    temporary
        .persist(output)
        .map_err(|error| ImportError::Io(error.error))?;
    Ok(())
}

fn hash_file(path: &Path, display: &str) -> Result<String, ImportError> {
    let mut file = File::open(path)?;
    let mut first = [0_u8; 128];
    let first_len = file.read(&mut first)?;
    if first[..first_len].starts_with(b"version https://git-lfs.github.com/spec/v1") {
        return Err(ImportError::GitLfs(display.to_owned()));
    }
    let mut hasher = Sha256::new();
    hasher.update(&first[..first_len]);
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

fn validate_text(field: &str, value: &str) -> Result<(), ImportError> {
    if value.trim().is_empty() || value.len() > 256 {
        return Err(ImportError::Manifest(format!(
            "the {field} field is invalid"
        )));
    }
    Ok(())
}

fn safe_virtual_path(value: &str) -> Result<(), ImportError> {
    if value.is_empty()
        || value.len() > 4096
        || value.starts_with('/')
        || value.contains('\\')
        || value.contains(':')
        || value.contains('\0')
        || value
            .split('/')
            .any(|part| part.is_empty() || matches!(part, "." | ".."))
    {
        return Err(ImportError::UnsafePath(value.to_owned()));
    }
    Ok(())
}

/// The game meant by one of the names authors use, such as `ddd` or `kh3d`.
pub fn known_game(name: &str) -> Option<&'static str> {
    map_game(name).ok().map(|(game, _)| game)
}

fn map_game(game: &str) -> Result<(&'static str, &'static str), ImportError> {
    match game.trim().to_ascii_lowercase().as_str() {
        "kh1" | "kh1-final-mix" => Ok(("kh1-final-mix", "pc-hd-1.5-2.5")),
        "kh2" | "kh2-final-mix" => Ok(("kh2-final-mix", "pc-hd-1.5-2.5")),
        "recom" | "com" | "kh-re-chain-of-memories" => {
            Ok(("kh-re-chain-of-memories", "pc-hd-1.5-2.5"))
        }
        "bbs" | "kh-birth-by-sleep-final-mix" => {
            Ok(("kh-birth-by-sleep-final-mix", "pc-hd-1.5-2.5"))
        }
        "ddd" | "kh3d" | "kh-dream-drop-distance-hd" => {
            Ok(("kh-dream-drop-distance-hd", "pc-hd-2.8"))
        }
        "kh0.2" | "kh02" | "kh-0.2-birth-by-sleep" => Ok(("kh-0.2-birth-by-sleep", "pc-hd-2.8")),
        "kh3" | "kh3-remind" => Ok(("kh3-remind", "pc-kh3-remind")),
        other => Err(ImportError::UnsupportedGame(other.to_owned())),
    }
}

fn validate_collection_scope(
    manifest: &LegacyManifest,
) -> Result<Option<Vec<String>>, ImportError> {
    if !manifest.is_collection {
        if !manifest.collection_games.is_empty()
            || manifest
                .assets
                .iter()
                .any(|asset| asset.game.is_some() || asset.collection_optional)
        {
            return Err(ImportError::Manifest(
                "Collection-only fields require isCollection: true.".into(),
            ));
        }
        return Ok(None);
    }
    if manifest.game.is_some() {
        return Err(ImportError::Manifest(
            "A collection manifest cannot also declare one top-level game.".into(),
        ));
    }
    if manifest.collection_games.is_empty() {
        return Err(ImportError::Manifest(
            "A collection manifest must declare collectionGames.".into(),
        ));
    }
    let mut games = Vec::new();
    let mut unique = BTreeSet::new();
    for declared in &manifest.collection_games {
        let (game, _) = map_game(declared)?;
        if !unique.insert(game) {
            return Err(ImportError::Manifest(
                "A collection game may only be declared once.".into(),
            ));
        }
        games.push(game.to_owned());
    }
    for asset in &manifest.assets {
        let Some(declared) = asset.game.as_deref() else {
            continue;
        };
        let (game, _) = map_game(declared)?;
        if !unique.contains(game) {
            return Err(ImportError::Manifest(format!(
                "Asset '{}' targets a game not listed in collectionGames.",
                asset.name
            )));
        }
    }
    Ok(Some(games))
}

fn resolve_manifest_game(
    manifest: &LegacyManifest,
    selected: Option<&str>,
) -> Result<(&'static str, &'static str), ImportError> {
    let Some(collection_games) = validate_collection_scope(manifest)? else {
        return resolve_game(manifest.game.as_deref(), selected);
    };
    let selected = selected.ok_or(ImportError::GameSelectionRequired)?;
    let selected = map_game(selected)?;
    if !collection_games.iter().any(|game| game == selected.0) {
        return Err(ImportError::CollectionGameMismatch {
            selected: selected.0.to_owned(),
        });
    }
    Ok(selected)
}

fn select_collection_game(
    mut manifest: LegacyManifest,
    selected: &str,
) -> Result<LegacyManifest, ImportError> {
    let Some(collection_games) = validate_collection_scope(&manifest)? else {
        return Ok(manifest);
    };
    if !collection_games.iter().any(|game| game == selected) {
        return Err(ImportError::CollectionGameMismatch {
            selected: selected.to_owned(),
        });
    }
    for asset in &mut manifest.assets {
        if let Some(game) = &mut asset.game {
            *game = map_game(game)?.0.to_owned();
        }
    }
    manifest
        .assets
        .retain(|asset| asset.game.as_deref().is_none_or(|game| game == selected));
    if manifest.assets.is_empty() {
        return Err(ImportError::EmptyCollectionGame);
    }
    manifest.game = Some(selected.to_owned());
    manifest.is_collection = false;
    manifest.collection_games.clear();
    for asset in &mut manifest.assets {
        asset.game = None;
    }
    Ok(manifest)
}

fn resolve_game(
    declared: Option<&str>,
    selected: Option<&str>,
) -> Result<(&'static str, &'static str), ImportError> {
    let declared = declared.and_then(|value| map_game(value).ok());
    let selected = selected.map(map_game).transpose()?;
    match (declared, selected) {
        (Some(declared), Some(selected)) if declared != selected => {
            Err(ImportError::GameMismatch {
                declared: declared.0.to_owned(),
                selected: selected.0.to_owned(),
            })
        }
        (Some(game), _) | (None, Some(game)) => Ok(game),
        (None, None) => Err(ImportError::GameSelectionRequired),
    }
}

fn privileged_target(target: &str) -> bool {
    let target = target.to_ascii_lowercase();
    target.starts_with("scripts/")
        || [".lua", ".dll", ".exe", ".bat", ".cmd", ".ps1"]
            .iter()
            .any(|extension| target.ends_with(extension))
}

fn repository_id(url: &Url) -> String {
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

fn scoped_repository_id(url: &Url, game: &str) -> String {
    // Explicit choices for a manifest without a game must never share a cache key.
    format!("{}.{game}", package_id_prefix(url))
}

fn translate_dependencies(
    dependencies: &[LegacyDependency],
    game: &str,
    package_id: &str,
) -> Result<Vec<PackageDependency>, ImportError> {
    let mut ids = BTreeSet::new();
    dependencies
        .iter()
        .map(|dependency| {
            let repository = format!("external.github.com.{}", dependency.name.replace('/', "."));
            let id = format!(
                "{}.{}",
                repository.chars().take(88).collect::<String>(),
                game
            );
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
                optional: false,
            })
        })
        .collect()
}

fn is_public_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => is_public_ipv4(ip),
        IpAddr::V6(ip) => is_public_ipv6(ip),
    }
}

fn is_public_ipv4(ip: Ipv4Addr) -> bool {
    let [a, b, c, _] = ip.octets();
    !(ip.is_private()
        || ip.is_loopback()
        || ip.is_link_local()
        || ip.is_multicast()
        || ip.is_unspecified()
        || ip == Ipv4Addr::BROADCAST
        || a == 0
        || (a == 100 && (64..=127).contains(&b))
        || (a == 192 && b == 0 && c == 0)
        || (a == 192 && b == 0 && c == 2)
        || (a == 198 && (b == 18 || b == 19))
        || (a == 198 && b == 51 && c == 100)
        || (a == 203 && b == 0 && c == 113)
        || a >= 240)
}

fn is_public_ipv6(ip: Ipv6Addr) -> bool {
    let segments = ip.segments();
    !(ip.is_loopback()
        || ip.is_unspecified()
        || ip.is_unique_local()
        || ip.is_unicast_link_local()
        || ip.is_multicast()
        || (segments[0] == 0x2001 && segments[1] == 0x0db8)
        || ip
            .to_ipv4_mapped()
            .is_some_and(|mapped| !is_public_ipv4(mapped)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_git_download_advances_with_the_objects_received() {
        assert_eq!(
            transfer_step(900, (0, 640), (0, 0)),
            ("receiving", 900, None)
        );
        assert_eq!(
            transfer_step(96_000_000, (320, 640), (0, 0)),
            ("receiving", 96_000_000, Some(192_000_000))
        );
        assert_eq!(
            transfer_step(213, (640, 640), (0, 0)),
            ("receiving", 213, Some(213))
        );
        assert_eq!(
            transfer_step(213, (640, 640), (5, 17)),
            ("extracting", 5, Some(17))
        );
        assert_eq!(transfer_step(0, (0, 0), (0, 0)), ("receiving", 0, None));
    }

    fn write_legacy_zip(path: &Path, entries: &[(&str, &[u8])]) {
        let file = File::create(path).unwrap();
        let mut archive = zip::ZipWriter::new(file);
        let options = SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated)
            .unix_permissions(0o644);
        for (name, bytes) in entries {
            archive.start_file(*name, options).unwrap();
            archive.write_all(bytes).unwrap();
        }
        archive.finish().unwrap();
    }

    fn synthetic_rgba_png() -> Vec<u8> {
        let mut output = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut output, 1, 1);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header().unwrap();
            writer.write_image_data(&[10, 20, 30, 255]).unwrap();
        }
        output
    }

    #[test]
    fn reviews_and_translates_a_wrapped_legacy_zip() {
        let source = tempfile::tempdir().unwrap();
        let staging = tempfile::tempdir().unwrap();
        let packages = tempfile::tempdir().unwrap();
        let archive = source.path().join("legacy.zip");
        write_legacy_zip(
            &archive,
            &[
                (
                    "portable-mod/mod.yml",
                    b"title: Portable fixture\ngame: kh2\nassets:\n- name: remastered/a.bin\n  method: copy\n  source:\n  - name: files/a.bin\n",
                ),
                ("portable-mod/files/a.bin", b"synthetic payload"),
            ],
        );

        let prepared =
            inspect_legacy_archive_with_progress(&archive, staging.path(), &|_, _, _| {}).unwrap();
        assert_eq!(prepared.review().title, "Portable fixture");
        assert_eq!(
            prepared.review().detected_game.as_deref(),
            Some("kh2-final-mix")
        );
        assert_eq!(prepared.review().files, ["remastered/a.bin"]);
        let imported = prepared.finish(packages.path(), None).unwrap();
        let package = moogle_mod_package::ModPackage::open(
            imported.package_path,
            &moogle_mod_package::PackageLimits::default(),
        )
        .unwrap();
        package.verify_all().unwrap();
    }

    #[test]
    fn internal_copy_sources_become_content_free_version_four_operations() {
        let checkout = tempfile::tempdir().unwrap();
        let output = tempfile::tempdir().unwrap();
        fs::write(
            checkout.path().join("mod.yml"),
            "title: Original source fixture\ngame: kh2\nassets:\n- name: obj/destination.bin\n  method: copy\n  source:\n  - name: obj/original.bin\n    type: internal\n- name: obj/archive.bar\n  method: binarc\n  source:\n  - name: DATA\n    type: Binary\n    method: copy\n    source:\n    - name: obj/nested-original.bin\n      type: internal\n",
        )
        .unwrap();

        let imported = translate_checkout(
            checkout.path(),
            &Url::parse("https://example.org/team/original-source-fixture").unwrap(),
            "0123456789abcdef",
            output.path(),
            None,
        )
        .unwrap();
        let package = moogle_mod_package::ModPackage::open(
            imported.package_path,
            &moogle_mod_package::PackageLimits::default(),
        )
        .unwrap();
        package.verify_all().unwrap();
        assert_eq!(package.manifest().format_version, 4);
        let operations = &package.manifest().variants[0].operations;
        assert!(matches!(
            operations[0].action(&package.manifest().id),
            moogle_domain::PatchAction::CopyOriginal(moogle_domain::AssetTarget::Path(path))
                if path.as_str() == "obj/original.bin"
        ));
        let moogle_domain::PatchAction::Transform(recipe) =
            operations[1].action(&package.manifest().id)
        else {
            panic!("second operation should be an archive recipe");
        };
        assert!(matches!(
            &recipe.entries[0].action,
            moogle_domain::ArchiveEntryAction::CopyOriginal(
                moogle_domain::AssetTarget::Path(path)
            ) if path.as_str() == "obj/nested-original.bin"
        ));
    }

    #[test]
    fn pc_review_excludes_ps2_only_targets_scripts_and_recipe_warnings() {
        let source = tempfile::tempdir().unwrap();
        let staging = tempfile::tempdir().unwrap();
        let archive = source.path().join("platforms.zip");
        write_legacy_zip(
            &archive,
            &[
                (
                    "mod.yml",
                    b"title: Platform review fixture\ngame: kh2\nassets:\n- name: remastered/pc.bin\n  method: copy\n  platform: both\n  source:\n  - name: files/pc.bin\n- name: scripts/ignored.lua\n  method: unsupported-ps2-recipe\n  platform: ps2\n  source:\n  - name: absent.lua\n",
                ),
                ("files/pc.bin", b"synthetic payload"),
            ],
        );

        let prepared =
            inspect_legacy_archive_with_progress(&archive, staging.path(), &|_, _, _| {}).unwrap();
        let review = prepared.review();
        assert!(review.can_import);
        assert_eq!(review.files, ["remastered/pc.bin"]);
        assert!(review.scripts.is_empty());
        assert_eq!(review.disabled_optional_assets, 0);
        assert!(
            review
                .warnings
                .iter()
                .all(|warning| !warning.contains("unsupported-ps2-recipe"))
        );
    }

    #[test]
    fn declared_legacy_logo_is_reviewed_and_preserved_as_package_icon() {
        let source = tempfile::tempdir().unwrap();
        let staging = tempfile::tempdir().unwrap();
        let packages = tempfile::tempdir().unwrap();
        let archive = source.path().join("legacy-logo.zip");
        let logo = synthetic_rgba_png();
        write_legacy_zip(
            &archive,
            &[
                (
                    "mod.yml",
                    b"title: Logo fixture\nlogo: artwork/custom.brand\ngame: kh2\nassets:\n- name: remastered/a.bin\n  method: copy\n  source:\n  - name: files/a.bin\n",
                ),
                ("artwork/custom.brand", &logo),
                ("files/a.bin", b"synthetic payload"),
            ],
        );

        let prepared =
            inspect_legacy_archive_with_progress(&archive, staging.path(), &|_, _, _| {}).unwrap();
        assert!(
            prepared
                .review()
                .icon
                .as_deref()
                .is_some_and(|icon| icon.starts_with("data:image/png;base64,"))
        );
        assert!(
            prepared
                .review()
                .warnings
                .iter()
                .all(|warning| { !warning.contains("declared logo could not be read") })
        );

        let imported = prepared.finish(packages.path(), None).unwrap();
        assert!(
            imported
                .package_path
                .file_name()
                .unwrap()
                .to_string_lossy()
                .ends_with("-recipe50.khmod")
        );
        let package = moogle_mod_package::ModPackage::open(
            imported.package_path,
            &moogle_mod_package::PackageLimits::default(),
        )
        .unwrap();
        package.verify_all().unwrap();
        let icon = package.presentation(false).unwrap().icon.unwrap();
        assert_eq!(icon.name, "media/icon.png");
        assert_eq!(icon.mime, "image/png");
        assert_eq!(icon.bytes, logo);
    }

    #[test]
    fn rejects_unsafe_or_ambiguous_legacy_zip_layouts_without_leaving_a_checkout() {
        let source = tempfile::tempdir().unwrap();
        for (name, entries) in [
            (
                "traversal.zip",
                vec![
                    ("mod.yml", b"title: Invalid\nassets: []".as_slice()),
                    ("../escape.bin", b"escape".as_slice()),
                ],
            ),
            (
                "outside-wrapper.zip",
                vec![
                    ("wrapper/mod.yml", b"title: Invalid\nassets: []".as_slice()),
                    ("outside.bin", b"outside".as_slice()),
                ],
            ),
            (
                "collision.zip",
                vec![
                    ("mod.yml", b"title: Invalid\nassets: []".as_slice()),
                    ("Data.bin", b"first".as_slice()),
                    ("data.bin", b"second".as_slice()),
                ],
            ),
            (
                "windows-alternate-stream.zip",
                vec![
                    ("mod.yml", b"title: Invalid\nassets: []".as_slice()),
                    ("files/payload.bin:stream", b"hidden".as_slice()),
                ],
            ),
            (
                "ambiguous-separator.zip",
                vec![
                    ("mod.yml", b"title: Invalid\nassets: []".as_slice()),
                    ("files//payload.bin", b"ambiguous".as_slice()),
                ],
            ),
        ] {
            let archive = source.path().join(name);
            write_legacy_zip(&archive, &entries);
            let staging = tempfile::tempdir().unwrap();
            assert!(
                inspect_legacy_archive_with_progress(&archive, staging.path(), &|_, _, _| {},)
                    .is_err(),
                "accepted {name}"
            );
            assert_eq!(fs::read_dir(staging.path()).unwrap().count(), 0);
        }
    }

    #[test]
    fn rejects_a_high_ratio_legacy_zip_before_extraction() {
        let source = tempfile::tempdir().unwrap();
        let staging = tempfile::tempdir().unwrap();
        let archive = source.path().join("ratio.zip");
        let payload = vec![b'A'; 100 * 1024 * 1024];
        write_legacy_zip(
            &archive,
            &[
                ("mod.yml", b"title: Invalid\nassets: []"),
                ("payload.bin", &payload),
            ],
        );
        assert!(matches!(
            inspect_legacy_archive_with_progress(&archive, staging.path(), &|_, _, _| {}),
            Err(ImportError::TooLarge)
        ));
        assert_eq!(fs::read_dir(staging.path()).unwrap().count(), 0);
    }

    #[test]
    fn bdscript_is_compiled_into_a_verified_archive_payload() {
        let checkout = tempfile::tempdir().unwrap();
        let output = tempfile::tempdir().unwrap();
        fs::create_dir_all(checkout.path().join("scripts/parts")).unwrap();
        fs::write(
            checkout.path().join("scripts/main.bdscript"),
            b"---\nName: fixture\nWorkSize: 64\nStackSize: 64\nTempSize: 64\nTriggers:\n- Key: 0\n  Addr: entry\n---\n%include \"parts/body.inc\"\n",
        )
        .unwrap();
        fs::write(
            checkout.path().join("scripts/parts/body.inc"),
            b"section .text\nentry:\nret\n",
        )
        .unwrap();
        fs::write(
            checkout.path().join("mod.yml"),
            "title: BDX fixture\ngame: kh2\nassets:\n- name: obj/example.bar\n  method: binarc\n  source:\n  - name: test\n    type: Bdx\n    method: bdscript\n    source:\n    - name: scripts/main.bdscript\n",
        )
        .unwrap();

        let imported = translate_checkout(
            checkout.path(),
            &Url::parse("https://example.org/team/bdx-fixture").unwrap(),
            "0123456789abcdef",
            output.path(),
            None,
        )
        .unwrap();
        let package = moogle_mod_package::ModPackage::open(
            &imported.package_path,
            &moogle_mod_package::PackageLimits::default(),
        )
        .unwrap();
        package.verify_all().unwrap();
        assert!(matches!(
            package.manifest().variants[0].operations[0].action(&package.manifest().id),
            moogle_domain::PatchAction::Transform(_)
        ));

        let mut archive = zip::ZipArchive::new(File::open(imported.package_path).unwrap()).unwrap();
        let mut payload = Vec::new();
        archive
            .by_name("content/source/00000000.bin")
            .unwrap()
            .read_to_end(&mut payload)
            .unwrap();
        assert_eq!(&payload[..7], b"fixture");
        assert_eq!(&payload[payload.len() - 2..], &0x0089_u16.to_le_bytes());
    }

    #[test]
    fn image_recipes_become_verified_generated_payloads() {
        let checkout = tempfile::tempdir().unwrap();
        let output = tempfile::tempdir().unwrap();
        fs::create_dir(checkout.path().join("images")).unwrap();
        let png = synthetic_rgba_png();
        fs::write(checkout.path().join("images/first.png"), &png).unwrap();
        fs::write(checkout.path().join("images/second.png"), &png).unwrap();
        fs::write(
            checkout.path().join("mod.yml"),
            "title: Image fixture\ngame: kh2\nassets:\n- name: image/example.imd\n  method: imgd\n  source:\n  - name: images/first.png\n- name: image/example.fac\n  method: fac\n  source:\n  - name: images/first.png\n  - name: images/second.png\n",
        )
        .unwrap();

        let imported = translate_checkout(
            checkout.path(),
            &Url::parse("https://example.org/team/image-fixture").unwrap(),
            "0123456789abcdef",
            output.path(),
            None,
        )
        .unwrap();
        let package = moogle_mod_package::ModPackage::open(
            &imported.package_path,
            &moogle_mod_package::PackageLimits::default(),
        )
        .unwrap();
        package.verify_all().unwrap();
        assert_eq!(package.manifest().variants[0].operations.len(), 2);

        let mut archive = zip::ZipArchive::new(File::open(imported.package_path).unwrap()).unwrap();
        let mut fac = Vec::new();
        archive
            .by_name("content/source/00000000.bin")
            .unwrap()
            .read_to_end(&mut fac)
            .unwrap();
        assert_eq!(&fac[..4], b"IMGD");
        assert_eq!(&fac[0x800..0x804], b"IMGD");
        let mut image = Vec::new();
        archive
            .by_name("content/source/00000001.bin")
            .unwrap()
            .read_to_end(&mut image)
            .unwrap();
        moogle_formats_kh2_image::validate_imgd(&image).unwrap();
    }

    #[test]
    fn pc_image_recipe_packages_only_the_declared_high_definition_source() {
        let checkout = tempfile::tempdir().unwrap();
        let output = tempfile::tempdir().unwrap();
        fs::create_dir(checkout.path().join("images")).unwrap();
        fs::write(
            checkout.path().join("images/example-hd.png"),
            synthetic_rgba_png(),
        )
        .unwrap();
        fs::write(
            checkout.path().join("mod.yml"),
            "title: HD image fixture\ngame: kh2\nassets:\n- name: image/example.imd\n  method: imgd\n  source:\n  - name: images/console-fallback.png\n    highdef: images/example-hd.png\n",
        )
        .unwrap();

        let imported = translate_checkout(
            checkout.path(),
            &Url::parse("https://example.org/team/hd-image-fixture").unwrap(),
            "0123456789abcdef",
            output.path(),
            None,
        )
        .unwrap();
        let package = moogle_mod_package::ModPackage::open(
            &imported.package_path,
            &moogle_mod_package::PackageLimits::default(),
        )
        .unwrap();
        package.verify_all().unwrap();
        let mut archive = zip::ZipArchive::new(File::open(imported.package_path).unwrap()).unwrap();
        assert!(archive.by_name("content/source/00000000.bin").is_ok());
        assert_eq!(archive.len(), 2);
    }

    #[test]
    fn imgz_recipes_become_indexed_package_transforms() {
        let checkout = tempfile::tempdir().unwrap();
        let output = tempfile::tempdir().unwrap();
        fs::create_dir(checkout.path().join("images")).unwrap();
        let png = synthetic_rgba_png();
        fs::write(checkout.path().join("images/first.png"), &png).unwrap();
        fs::write(checkout.path().join("images/second.png"), &png).unwrap();
        fs::write(
            checkout.path().join("mod.yml"),
            "title: IMGZ fixture\ngame: kh2\nassets:\n- name: image/example.imz\n  method: imz\n  source:\n  - name: images/first.png\n    index: 1\n  - name: images/second.png\n    index: 0\n- name: obj/example.bar\n  method: binarc\n  source:\n  - name: pics\n    type: imgz\n    method: imgz\n    source:\n    - name: images/first.png\n      index: 0\n",
        )
        .unwrap();

        let imported = translate_checkout(
            checkout.path(),
            &Url::parse("https://example.org/team/imgz-fixture").unwrap(),
            "0123456789abcdef",
            output.path(),
            None,
        )
        .unwrap();
        let package = moogle_mod_package::ModPackage::open(
            &imported.package_path,
            &moogle_mod_package::PackageLimits::default(),
        )
        .unwrap();
        package.verify_all().unwrap();
        let operations = &package.manifest().variants[0].operations;
        assert_eq!(operations.len(), 2);
        let moogle_domain::PatchAction::Transform(root) =
            operations[0].action(&package.manifest().id)
        else {
            panic!("expected root IMGZ transform");
        };
        assert_eq!(root.format, moogle_domain::ArchiveFormat::Imgz);
        assert_eq!(
            root.entries
                .iter()
                .map(|entry| entry.selector.clone())
                .collect::<Vec<_>>(),
            vec![
                moogle_domain::ArchiveEntrySelector::Position(1),
                moogle_domain::ArchiveEntrySelector::Position(2)
            ]
        );
        let moogle_domain::PatchAction::Transform(outer) =
            operations[1].action(&package.manifest().id)
        else {
            panic!("expected outer archive transform");
        };
        let moogle_domain::ArchiveEntryAction::Transform(nested) = &outer.entries[0].action else {
            panic!("expected nested IMGZ transform");
        };
        assert_eq!(
            outer.entries[0].selector,
            moogle_domain::ArchiveEntrySelector::Named {
                kind: 29,
                name: *b"pics"
            }
        );
        assert_eq!(nested.format, moogle_domain::ArchiveFormat::Imgz);
    }

    #[test]
    fn multi_copy_package_contains_every_target_and_one_shared_payload() {
        let checkout = tempfile::tempdir().unwrap();
        let output = tempfile::tempdir().unwrap();
        fs::create_dir(checkout.path().join("files")).unwrap();
        fs::write(checkout.path().join("files/data.bin"), b"synthetic").unwrap();
        fs::write(checkout.path().join("mod.yml"), "title: Multi\ngame: kh2\nassets:\n- name: msg/us/data.bin\n  method: copy\n  platform: pc\n  required: true\n  multi:\n  - name: msg/fr/data.bin\n  - name: msg\\sp\\data.bin\n  source:\n  - name: files\\data.bin\n").unwrap();
        let imported = translate_checkout(
            checkout.path(),
            &Url::parse("https://example.org/team/mod").unwrap(),
            "0123456789abcdef",
            output.path(),
            None,
        )
        .unwrap();
        let package = moogle_mod_package::ModPackage::open(
            &imported.package_path,
            &moogle_mod_package::PackageLimits::default(),
        )
        .unwrap();
        package.verify_all().unwrap();
        assert_eq!(package.manifest().variants[0].operations.len(), 3);
        assert!(
            package.manifest().variants[0]
                .operations
                .iter()
                .all(moogle_mod_package::OperationSpec::target_is_optional)
        );
        let archive = zip::ZipArchive::new(File::open(imported.package_path).unwrap()).unwrap();
        assert_eq!(archive.len(), 2); // manifest plus one shared source
    }

    #[test]
    fn pc_import_accepts_both_and_ignores_ps2_only_recipes() {
        let checkout = tempfile::tempdir().unwrap();
        let output = tempfile::tempdir().unwrap();
        fs::write(checkout.path().join("pc.bin"), b"pc payload").unwrap();
        fs::write(
            checkout.path().join("mod.yml"),
            "title: Platform fixture\ngame: kh2\nassets:\n- name: remastered/pc.bin\n  method: copy\n  platform: both\n  source:\n  - name: pc.bin\n- name: ignored.bin\n  method: unsupported-ps2-recipe\n  platform: ps2\n  source:\n  - name: absent.bin\n",
        )
        .unwrap();

        let imported = translate_checkout(
            checkout.path(),
            &Url::parse("https://example.org/team/platform-fixture").unwrap(),
            "0123456789abcdef",
            output.path(),
            None,
        )
        .unwrap();
        let package = moogle_mod_package::ModPackage::open(
            imported.package_path,
            &moogle_mod_package::PackageLimits::default(),
        )
        .unwrap();
        package.verify_all().unwrap();
        let operations = &package.manifest().variants[0].operations;
        assert_eq!(operations.len(), 1);
        assert_eq!(
            operations[0].target(),
            moogle_domain::AssetTarget::Path(
                moogle_domain::VirtualPath::new("remastered/pc.bin").unwrap()
            )
        );
    }

    #[test]
    fn legacy_dependencies_become_verified_game_scoped_constraints() {
        let checkout = tempfile::tempdir().unwrap();
        let output = tempfile::tempdir().unwrap();
        fs::write(checkout.path().join("source.bin"), b"synthetic").unwrap();
        fs::write(
            checkout.path().join("mod.yml"),
            "title: Dependant fixture\ngame: kh2\ndependencies:\n- name: OpenKH/Shared-Assets.git\nassets:\n- name: remastered/example.bin\n  method: copy\n  source:\n  - name: source.bin\n",
        )
        .unwrap();

        let imported = translate_checkout(
            checkout.path(),
            &Url::parse("https://example.org/team/dependant-fixture").unwrap(),
            "0123456789abcdef",
            output.path(),
            None,
        )
        .unwrap();
        assert!(
            imported
                .package_path
                .file_name()
                .unwrap()
                .to_string_lossy()
                .ends_with("-recipe50.khmod")
        );
        let package = moogle_mod_package::ModPackage::open(
            imported.package_path,
            &moogle_mod_package::PackageLimits::default(),
        )
        .unwrap();
        package.verify_all().unwrap();
        let dependency = &package.manifest().dependencies[0];
        assert_eq!(
            dependency.id.as_str(),
            "external.github.com.openkh.shared-assets.kh2-final-mix"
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

        let checkout = tempfile::tempdir().unwrap();
        let output = tempfile::tempdir().unwrap();
        fs::write(checkout.path().join("source.bin"), b"synthetic").unwrap();
        fs::write(
            checkout.path().join("mod.yml"),
            "title: Self reference\ngame: kh2\ndependencies:\n- name: Team/Main\nassets:\n- name: remastered/example.bin\n  method: copy\n  source:\n  - name: source.bin\n",
        )
        .unwrap();
        let result = translate_checkout(
            checkout.path(),
            &Url::parse("https://github.com/team/main.git").unwrap(),
            "0123456789abcdef",
            output.path(),
            None,
        );
        assert!(matches!(result, Err(ImportError::Manifest(_))));
        assert_eq!(fs::read_dir(output.path()).unwrap().count(), 0);
    }

    #[test]
    fn explicit_legacy_package_becomes_a_verified_partitioned_target() {
        let checkout = tempfile::tempdir().unwrap();
        let output = tempfile::tempdir().unwrap();
        fs::write(checkout.path().join("source.bin"), b"synthetic").unwrap();
        fs::write(
            checkout.path().join("mod.yml"),
            "title: Routed fixture\ngame: kh2\nassets:\n- name: menu/us/example.bin\n  package: KH2_FIFTH\n  method: copy\n  source:\n  - name: source.bin\n",
        )
        .unwrap();
        let imported = translate_checkout(
            checkout.path(),
            &Url::parse("https://example.org/team/routed-fixture").unwrap(),
            "0123456789abcdef",
            output.path(),
            None,
        )
        .unwrap();
        assert!(
            imported
                .package_path
                .file_name()
                .unwrap()
                .to_string_lossy()
                .ends_with("-recipe50.khmod")
        );
        let package = moogle_mod_package::ModPackage::open(
            imported.package_path,
            &moogle_mod_package::PackageLimits::default(),
        )
        .unwrap();
        package.verify_all().unwrap();
        assert_eq!(package.manifest().format_version, 2);
        assert!(matches!(
            package.manifest().variants[0].operations[0].target(),
            moogle_domain::AssetTarget::PartitionedPath { partition, path }
                if partition.as_str() == "kh2_fifth"
                    && path.as_str() == "menu/us/example.bin"
        ));
    }

    #[test]
    fn mixed_recipes_never_create_a_partial_copy_package() {
        let checkout = tempfile::tempdir().unwrap();
        let output = tempfile::tempdir().unwrap();
        fs::write(checkout.path().join("mod.yml"), "title: Mixed\ngame: kh2\nassets:\n- name: dll/example.dll\n  method: copy\n  source:\n  - name: example.dll\n- name: table.bin\n  method: binarc\n  source:\n  - name: item\n    type: List\n    method: listpatch\n    source:\n    - name: table.yml\n      type: unknown_table\n").unwrap();
        let result = translate_checkout(
            checkout.path(),
            &Url::parse("https://example.org/team/mod").unwrap(),
            "0123456789abcdef",
            output.path(),
            None,
        );
        assert!(matches!(result, Err(ImportError::UnsupportedMethod(_))));
        assert_eq!(fs::read_dir(output.path()).unwrap().count(), 0);
    }

    #[test]
    fn indexed_archive_copy_becomes_a_verified_native_v2_recipe() {
        let checkout = tempfile::tempdir().unwrap();
        let output = tempfile::tempdir().unwrap();
        fs::create_dir(checkout.path().join("files")).unwrap();
        fs::write(checkout.path().join("files/replacement.bin"), b"synthetic").unwrap();
        fs::write(
            checkout.path().join("mod.yml"),
            "title: Archive fixture\ngame: kh2\nassets:\n- name: obj/example.bar\n  method: binarc\n  source:\n  - index: 2\n    method: copy\n    source:\n    - name: files/replacement.bin\n",
        )
        .unwrap();
        let imported = translate_checkout(
            checkout.path(),
            &Url::parse("https://example.org/team/archive-fixture").unwrap(),
            "0123456789abcdef",
            output.path(),
            None,
        )
        .unwrap();
        let package = moogle_mod_package::ModPackage::open(
            imported.package_path,
            &moogle_mod_package::PackageLimits::default(),
        )
        .unwrap();
        package.verify_all().unwrap();
        assert_eq!(package.manifest().format_version, 2);
        assert!(matches!(
            package.manifest().variants[0].operations[0].action(&package.manifest().id),
            moogle_domain::PatchAction::Transform(_)
        ));
    }

    #[test]
    fn implicit_zero_archive_index_survives_verified_package_translation() {
        let checkout = tempfile::tempdir().unwrap();
        let output = tempfile::tempdir().unwrap();
        fs::create_dir(checkout.path().join("files")).unwrap();
        fs::write(checkout.path().join("files/replacement.bin"), b"synthetic").unwrap();
        fs::write(
            checkout.path().join("mod.yml"),
            "title: Archive fixture\ngame: kh2\nassets:\n- name: obj/example.bar\n  method: binarc\n  source:\n  - method: copy\n    source:\n    - name: files/replacement.bin\n",
        )
        .unwrap();
        let imported = translate_checkout(
            checkout.path(),
            &Url::parse("https://example.org/team/implicit-archive-fixture").unwrap(),
            "0123456789abcdef",
            output.path(),
            None,
        )
        .unwrap();
        let package = moogle_mod_package::ModPackage::open(
            imported.package_path,
            &moogle_mod_package::PackageLimits::default(),
        )
        .unwrap();
        package.verify_all().unwrap();
        let moogle_domain::PatchAction::Transform(recipe) =
            package.manifest().variants[0].operations[0].action(&package.manifest().id)
        else {
            panic!("expected archive recipe");
        };
        assert_eq!(
            recipe.entries[0].selector,
            moogle_domain::ArchiveEntrySelector::Position(0)
        );
    }

    #[test]
    fn model_archive_copies_become_verified_native_v2_recipes() {
        let checkout = tempfile::tempdir().unwrap();
        let output = tempfile::tempdir().unwrap();
        fs::create_dir(checkout.path().join("files")).unwrap();
        fs::write(checkout.path().join("files/model.bin"), b"model").unwrap();
        fs::write(checkout.path().join("files/texture.bin"), b"texture").unwrap();
        fs::write(
            checkout.path().join("mod.yml"),
            "title: Model archive fixture\ngame: kh2\nassets:\n- name: obj/example.bar\n  method: binarc\n  source:\n  - name: MDL0\n    type: Model\n    method: copy\n    source:\n    - name: files/model.bin\n  - name: TEX0\n    type: ModelTexture\n    method: copy\n    source:\n    - name: files/texture.bin\n",
        )
        .unwrap();
        let imported = translate_checkout(
            checkout.path(),
            &Url::parse("https://example.org/team/model-archive-fixture").unwrap(),
            "0123456789abcdef",
            output.path(),
            None,
        )
        .unwrap();
        let package = moogle_mod_package::ModPackage::open(
            imported.package_path,
            &moogle_mod_package::PackageLimits::default(),
        )
        .unwrap();
        package.verify_all().unwrap();
        let moogle_domain::PatchAction::Transform(recipe) =
            package.manifest().variants[0].operations[0].action(&package.manifest().id)
        else {
            panic!("expected archive recipe");
        };
        assert_eq!(
            recipe.entries[0].selector,
            moogle_domain::ArchiveEntrySelector::Named {
                kind: 4,
                name: *b"MDL0"
            }
        );
        assert_eq!(
            recipe.entries[1].selector,
            moogle_domain::ArchiveEntrySelector::Named {
                kind: 7,
                name: *b"TEX0"
            }
        );
        assert!(
            recipe
                .entries
                .iter()
                .all(|entry| matches!(entry.action, moogle_domain::ArchiveEntryAction::Replace(_)))
        );
    }

    #[test]
    fn nested_archives_remain_a_verified_recipe_tree() {
        let checkout = tempfile::tempdir().unwrap();
        let output = tempfile::tempdir().unwrap();
        fs::create_dir(checkout.path().join("files")).unwrap();
        fs::write(checkout.path().join("files/replacement.bin"), b"synthetic").unwrap();
        fs::write(
            checkout.path().join("mod.yml"),
            "title: Nested archive fixture\ngame: kh2\nassets:\n- name: obj/example.bar\n  method: binarc\n  source:\n  - name: NEST\n    type: Binary\n    method: binarc\n    motionsetType: Player\n    source:\n    - name: idle\n      type: Binary\n      method: copy\n      source:\n      - name: files/replacement.bin\n",
        )
        .unwrap();
        let imported = translate_checkout(
            checkout.path(),
            &Url::parse("https://example.org/team/nested-archive-fixture").unwrap(),
            "0123456789abcdef",
            output.path(),
            None,
        )
        .unwrap();
        let package = moogle_mod_package::ModPackage::open(
            imported.package_path,
            &moogle_mod_package::PackageLimits::default(),
        )
        .unwrap();
        package.verify_all().unwrap();
        let moogle_domain::PatchAction::Transform(recipe) =
            package.manifest().variants[0].operations[0].action(&package.manifest().id)
        else {
            panic!("expected outer archive recipe");
        };
        let moogle_domain::ArchiveEntryAction::Transform(nested) = &recipe.entries[0].action else {
            panic!("expected nested archive recipe");
        };
        assert_eq!(nested.format, moogle_domain::ArchiveFormat::BarV1Player);
        assert_eq!(
            nested.entries[0].selector,
            moogle_domain::ArchiveEntrySelector::Named {
                kind: 1,
                name: *b"idle"
            }
        );
        assert!(matches!(
            nested.entries[0].action,
            moogle_domain::ArchiveEntryAction::Replace(_)
        ));
    }

    #[test]
    fn bbs_arc_recipes_become_name_selected_native_transforms() {
        let checkout = tempfile::tempdir().unwrap();
        let output = tempfile::tempdir().unwrap();
        fs::create_dir(checkout.path().join("files")).unwrap();
        fs::write(checkout.path().join("files/first.bin"), b"first").unwrap();
        fs::write(checkout.path().join("files/nested.bin"), b"nested").unwrap();
        fs::write(
            checkout.path().join("mod.yml"),
            "title: BBS ARC fixture\ngame: bbs\nassets:\n- name: arc/example.arc\n  package: bbs_first\n  method: bbsarc\n  source:\n  - name: first.bin\n    method: copy\n    source:\n    - name: files/first.bin\n  - name: nested.arc\n    method: bbsarc\n    source:\n    - name: child.bin\n      method: copy\n      source:\n      - name: files/nested.bin\n",
        )
        .unwrap();
        let imported = translate_checkout(
            checkout.path(),
            &Url::parse("https://example.org/team/bbs-arc-fixture").unwrap(),
            "0123456789abcdef",
            output.path(),
            None,
        )
        .unwrap();
        let package = moogle_mod_package::ModPackage::open(
            imported.package_path,
            &moogle_mod_package::PackageLimits::default(),
        )
        .unwrap();
        package.verify_all().unwrap();
        let variant = &package.manifest().variants[0];
        assert_eq!(
            variant
                .games
                .iter()
                .map(|game| game.as_str())
                .collect::<Vec<_>>(),
            ["kh-birth-by-sleep-final-mix"]
        );
        let operation = &variant.operations[0];
        assert!(matches!(
            operation.target(),
            moogle_domain::AssetTarget::PartitionedPath { partition, path }
                if partition.as_str() == "bbs_first" && path.as_str() == "arc/example.arc"
        ));
        let moogle_domain::PatchAction::Transform(recipe) =
            operation.action(&package.manifest().id)
        else {
            panic!("expected BBS ARC transform");
        };
        assert_eq!(recipe.format, moogle_domain::ArchiveFormat::BbsArc);
        assert_eq!(
            recipe.entries[0].selector,
            moogle_domain::ArchiveEntrySelector::Name("first.bin".into())
        );
        let moogle_domain::ArchiveEntryAction::Transform(nested) = &recipe.entries[1].action else {
            panic!("expected nested BBS ARC transform");
        };
        assert_eq!(nested.format, moogle_domain::ArchiveFormat::BbsArc);
        assert_eq!(
            nested.entries[0].selector,
            moogle_domain::ArchiveEntrySelector::Name("child.bin".into())
        );
    }

    #[test]
    fn treasure_list_patch_becomes_a_verified_named_v2_recipe() {
        let checkout = tempfile::tempdir().unwrap();
        let output = tempfile::tempdir().unwrap();
        fs::create_dir(checkout.path().join("data")).unwrap();
        fs::write(
            checkout.path().join("data/treasures.yml"),
            b"2: { ItemId: 347 }",
        )
        .unwrap();
        fs::write(
            checkout.path().join("mod.yml"),
            "title: List fixture\ngame: kh2\nassets:\n- name: system.bin\n  method: binarc\n  source:\n  - name: trsr\n    type: List\n    method: listpatch\n    source:\n    - name: data/treasures.yml\n      type: trsr\n",
        )
        .unwrap();
        let imported = translate_checkout(
            checkout.path(),
            &Url::parse("https://example.org/team/list-fixture").unwrap(),
            "0123456789abcdef",
            output.path(),
            None,
        )
        .unwrap();
        let package = moogle_mod_package::ModPackage::open(
            imported.package_path,
            &moogle_mod_package::PackageLimits::default(),
        )
        .unwrap();
        package.verify_all().unwrap();
        let moogle_domain::PatchAction::Transform(recipe) =
            package.manifest().variants[0].operations[0].action(&package.manifest().id)
        else {
            panic!("expected archive recipe");
        };
        assert_eq!(
            recipe.entries[0].selector,
            moogle_domain::ArchiveEntrySelector::Named {
                kind: 2,
                name: *b"trsr"
            }
        );
        assert!(matches!(
            &recipe.entries[0].action,
            moogle_domain::ArchiveEntryAction::ListPatch {
                kind: moogle_domain::ListPatchKind::Kh2Treasure,
                patches
            } if patches.len() == 1
        ));
    }

    #[test]
    fn command_list_patch_becomes_a_verified_named_v2_recipe() {
        let checkout = tempfile::tempdir().unwrap();
        let output = tempfile::tempdir().unwrap();
        fs::create_dir(checkout.path().join("data")).unwrap();
        fs::write(
            checkout.path().join("data/commands.yml"),
            b"- { Id: 1, Execute: 3 }",
        )
        .unwrap();
        fs::write(
            checkout.path().join("mod.yml"),
            "title: Command fixture\ngame: kh2\nassets:\n- name: 03system.bin\n  method: binarc\n  source:\n  - name: cmd\n    type: List\n    method: listpatch\n    source:\n    - name: data/commands.yml\n      type: cmd\n",
        )
        .unwrap();
        let imported = translate_checkout(
            checkout.path(),
            &Url::parse("https://example.org/team/command-fixture").unwrap(),
            "0123456789abcdef",
            output.path(),
            None,
        )
        .unwrap();
        assert!(
            imported
                .package_path
                .file_name()
                .unwrap()
                .to_string_lossy()
                .ends_with("-recipe50.khmod")
        );
        let package = moogle_mod_package::ModPackage::open(
            imported.package_path,
            &moogle_mod_package::PackageLimits::default(),
        )
        .unwrap();
        package.verify_all().unwrap();
        let moogle_domain::PatchAction::Transform(recipe) =
            package.manifest().variants[0].operations[0].action(&package.manifest().id)
        else {
            panic!("expected archive recipe");
        };
        assert_eq!(
            recipe.entries[0].selector,
            moogle_domain::ArchiveEntrySelector::Named {
                kind: 2,
                name: *b"cmd\0"
            }
        );
        assert!(matches!(
            &recipe.entries[0].action,
            moogle_domain::ArchiveEntryAction::ListPatch {
                kind: moogle_domain::ListPatchKind::Kh2Command,
                patches
            } if patches.len() == 1
        ));
    }

    #[test]
    fn skeleton_list_patch_becomes_a_verified_named_v2_recipe() {
        let checkout = tempfile::tempdir().unwrap();
        let output = tempfile::tempdir().unwrap();
        fs::create_dir(checkout.path().join("data")).unwrap();
        fs::write(
            checkout.path().join("data/skeleton.yml"),
            b"- { CharacterId: 1, Bone1: 178, Bone2: 86 }",
        )
        .unwrap();
        fs::write(
            checkout.path().join("mod.yml"),
            "title: Skeleton fixture\ngame: kh2\nassets:\n- name: 03system.bin\n  method: binarc\n  source:\n  - name: sklt\n    type: List\n    method: listpatch\n    source:\n    - name: data/skeleton.yml\n      type: sklt\n",
        )
        .unwrap();
        let imported = translate_checkout(
            checkout.path(),
            &Url::parse("https://example.org/team/skeleton-fixture").unwrap(),
            "0123456789abcdef",
            output.path(),
            None,
        )
        .unwrap();
        assert!(
            imported
                .package_path
                .file_name()
                .unwrap()
                .to_string_lossy()
                .ends_with("-recipe50.khmod")
        );
        let package = moogle_mod_package::ModPackage::open(
            imported.package_path,
            &moogle_mod_package::PackageLimits::default(),
        )
        .unwrap();
        package.verify_all().unwrap();
        let moogle_domain::PatchAction::Transform(recipe) =
            package.manifest().variants[0].operations[0].action(&package.manifest().id)
        else {
            panic!("expected archive recipe");
        };
        assert_eq!(
            recipe.entries[0].selector,
            moogle_domain::ArchiveEntrySelector::Named {
                kind: 2,
                name: *b"sklt"
            }
        );
        assert!(matches!(
            &recipe.entries[0].action,
            moogle_domain::ArchiveEntryAction::ListPatch {
                kind: moogle_domain::ListPatchKind::Kh2Skeleton,
                patches
            } if patches.len() == 1
        ));
    }

    #[test]
    fn form_level_patch_becomes_a_verified_named_v2_recipe() {
        let checkout = tempfile::tempdir().unwrap();
        let output = tempfile::tempdir().unwrap();
        fs::create_dir(checkout.path().join("data")).unwrap();
        fs::write(
            checkout.path().join("data/fmlv.yml"),
            b"Final: [{ FormId: 5, FormLevel: 1, Ability: 578 }]",
        )
        .unwrap();
        fs::write(
            checkout.path().join("mod.yml"),
            "title: Form-level fixture\ngame: kh2\nassets:\n- name: 00battle.bin\n  method: binarc\n  source:\n  - name: fmlv\n    type: List\n    method: listpatch\n    source:\n    - name: data/fmlv.yml\n      type: fmlv\n",
        )
        .unwrap();
        let imported = translate_checkout(
            checkout.path(),
            &Url::parse("https://example.org/team/form-level-fixture").unwrap(),
            "0123456789abcdef",
            output.path(),
            None,
        )
        .unwrap();
        assert!(
            imported
                .package_path
                .file_name()
                .unwrap()
                .to_string_lossy()
                .ends_with("-recipe50.khmod")
        );
        let package = moogle_mod_package::ModPackage::open(
            imported.package_path,
            &moogle_mod_package::PackageLimits::default(),
        )
        .unwrap();
        package.verify_all().unwrap();
        let moogle_domain::PatchAction::Transform(recipe) =
            package.manifest().variants[0].operations[0].action(&package.manifest().id)
        else {
            panic!("expected archive recipe");
        };
        assert_eq!(
            recipe.entries[0].selector,
            moogle_domain::ArchiveEntrySelector::Named {
                kind: 2,
                name: *b"fmlv"
            }
        );
        assert!(matches!(
            &recipe.entries[0].action,
            moogle_domain::ArchiveEntryAction::ListPatch {
                kind: moogle_domain::ListPatchKind::Kh2FormLevel,
                patches
            } if patches.len() == 1
        ));
    }

    #[test]
    fn level_params_patch_becomes_a_verified_named_v2_recipe() {
        let checkout = tempfile::tempdir().unwrap();
        let output = tempfile::tempdir().unwrap();
        fs::create_dir(checkout.path().join("data")).unwrap();
        fs::write(
            checkout.path().join("data/lvpm.yml"),
            b"- { Level: 2, Strength: 45 }",
        )
        .unwrap();
        fs::write(
            checkout.path().join("mod.yml"),
            "title: Level-parameter fixture\ngame: kh2\nassets:\n- name: 00battle.bin\n  method: binarc\n  source:\n  - name: lvpm\n    type: List\n    method: listpatch\n    source:\n    - name: data/lvpm.yml\n      type: lvpm\n",
        )
        .unwrap();
        let imported = translate_checkout(
            checkout.path(),
            &Url::parse("https://example.org/team/level-parameter-fixture").unwrap(),
            "0123456789abcdef",
            output.path(),
            None,
        )
        .unwrap();
        assert!(
            imported
                .package_path
                .file_name()
                .unwrap()
                .to_string_lossy()
                .ends_with("-recipe50.khmod")
        );
        let package = moogle_mod_package::ModPackage::open(
            imported.package_path,
            &moogle_mod_package::PackageLimits::default(),
        )
        .unwrap();
        package.verify_all().unwrap();
        let moogle_domain::PatchAction::Transform(recipe) =
            package.manifest().variants[0].operations[0].action(&package.manifest().id)
        else {
            panic!("expected archive recipe");
        };
        assert_eq!(
            recipe.entries[0].selector,
            moogle_domain::ArchiveEntrySelector::Named {
                kind: 2,
                name: *b"lvpm"
            }
        );
        assert!(matches!(
            &recipe.entries[0].action,
            moogle_domain::ArchiveEntryAction::ListPatch {
                kind: moogle_domain::ListPatchKind::Kh2LevelParams,
                patches
            } if patches.len() == 1
        ));
    }

    #[test]
    fn level_up_patch_becomes_a_verified_named_v2_recipe() {
        let checkout = tempfile::tempdir().unwrap();
        let output = tempfile::tempdir().unwrap();
        fs::create_dir(checkout.path().join("data")).unwrap();
        fs::write(
            checkout.path().join("data/lvup.yml"),
            b"Sora: { 2: { Character: Sora, Level: 2, Exp: 100 } }",
        )
        .unwrap();
        fs::write(
            checkout.path().join("mod.yml"),
            "title: Level-up fixture\ngame: kh2\nassets:\n- name: 00battle.bin\n  method: binarc\n  source:\n  - name: lvup\n    type: List\n    method: listpatch\n    source:\n    - name: data/lvup.yml\n      type: lvup\n",
        )
        .unwrap();
        let imported = translate_checkout(
            checkout.path(),
            &Url::parse("https://example.org/team/level-up-fixture").unwrap(),
            "0123456789abcdef",
            output.path(),
            None,
        )
        .unwrap();
        assert!(
            imported
                .package_path
                .file_name()
                .unwrap()
                .to_string_lossy()
                .ends_with("-recipe50.khmod")
        );
        let package = moogle_mod_package::ModPackage::open(
            imported.package_path,
            &moogle_mod_package::PackageLimits::default(),
        )
        .unwrap();
        package.verify_all().unwrap();
        let moogle_domain::PatchAction::Transform(recipe) =
            package.manifest().variants[0].operations[0].action(&package.manifest().id)
        else {
            panic!("expected archive recipe");
        };
        assert_eq!(
            recipe.entries[0].selector,
            moogle_domain::ArchiveEntrySelector::Named {
                kind: 2,
                name: *b"lvup"
            }
        );
        assert!(matches!(
            &recipe.entries[0].action,
            moogle_domain::ArchiveEntryAction::ListPatch {
                kind: moogle_domain::ListPatchKind::Kh2LevelUp,
                patches
            } if patches.len() == 1
        ));
    }

    #[test]
    fn bonus_patch_becomes_a_verified_named_v2_recipe() {
        let checkout = tempfile::tempdir().unwrap();
        let output = tempfile::tempdir().unwrap();
        fs::create_dir(checkout.path().join("data")).unwrap();
        fs::write(
            checkout.path().join("data/bons.yml"),
            b"2: { Sora: { RewardId: 2, CharacterId: 1, HpIncrease: 10 } }",
        )
        .unwrap();
        fs::write(
            checkout.path().join("mod.yml"),
            "title: Bonus fixture\ngame: kh2\nassets:\n- name: 00battle.bin\n  method: binarc\n  source:\n  - name: bons\n    type: List\n    method: listpatch\n    source:\n    - name: data/bons.yml\n      type: bons\n",
        )
        .unwrap();
        let imported = translate_checkout(
            checkout.path(),
            &Url::parse("https://example.org/team/bonus-fixture").unwrap(),
            "0123456789abcdef",
            output.path(),
            None,
        )
        .unwrap();
        assert!(
            imported
                .package_path
                .file_name()
                .unwrap()
                .to_string_lossy()
                .ends_with("-recipe50.khmod")
        );
        let package = moogle_mod_package::ModPackage::open(
            imported.package_path,
            &moogle_mod_package::PackageLimits::default(),
        )
        .unwrap();
        package.verify_all().unwrap();
        let moogle_domain::PatchAction::Transform(recipe) =
            package.manifest().variants[0].operations[0].action(&package.manifest().id)
        else {
            panic!("expected archive recipe");
        };
        assert_eq!(
            recipe.entries[0].selector,
            moogle_domain::ArchiveEntrySelector::Named {
                kind: 2,
                name: *b"bons"
            }
        );
        assert!(matches!(
            &recipe.entries[0].action,
            moogle_domain::ArchiveEntryAction::ListPatch {
                kind: moogle_domain::ListPatchKind::Kh2Bonus,
                patches
            } if patches.len() == 1
        ));
    }

    #[test]
    fn prize_patch_becomes_a_verified_named_v2_recipe() {
        let checkout = tempfile::tempdir().unwrap();
        let output = tempfile::tempdir().unwrap();
        fs::create_dir(checkout.path().join("data")).unwrap();
        fs::write(
            checkout.path().join("data/prizes.yml"),
            b"- { Id: 1, BigHpOrbs: 2, Item1: 99 }",
        )
        .unwrap();
        fs::write(
            checkout.path().join("mod.yml"),
            "title: Prize fixture\ngame: kh2\nassets:\n- name: 00battle.bin\n  method: binarc\n  source:\n  - name: przt\n    type: List\n    method: listpatch\n    source:\n    - name: data/prizes.yml\n      type: przt\n",
        )
        .unwrap();
        let imported = translate_checkout(
            checkout.path(),
            &Url::parse("https://example.org/team/prize-fixture").unwrap(),
            "0123456789abcdef",
            output.path(),
            None,
        )
        .unwrap();
        let package = moogle_mod_package::ModPackage::open(
            imported.package_path,
            &moogle_mod_package::PackageLimits::default(),
        )
        .unwrap();
        package.verify_all().unwrap();
        let moogle_domain::PatchAction::Transform(recipe) =
            package.manifest().variants[0].operations[0].action(&package.manifest().id)
        else {
            panic!("expected archive recipe");
        };
        assert_eq!(
            recipe.entries[0].selector,
            moogle_domain::ArchiveEntrySelector::Named {
                kind: 2,
                name: *b"przt"
            }
        );
        assert!(matches!(
            &recipe.entries[0].action,
            moogle_domain::ArchiveEntryAction::ListPatch {
                kind: moogle_domain::ListPatchKind::Kh2Prize,
                patches
            } if patches.len() == 1
        ));
    }

    #[test]
    fn battle_level_patch_becomes_a_verified_named_v2_recipe() {
        let checkout = tempfile::tempdir().unwrap();
        let output = tempfile::tempdir().unwrap();
        fs::create_dir(checkout.path().join("data")).unwrap();
        fs::write(
            checkout.path().join("data/battle-levels.yml"),
            b"- { Id: 0, ProgressFlag: 4097, TwilightTown: 3 }",
        )
        .unwrap();
        fs::write(
            checkout.path().join("mod.yml"),
            "title: Battle level fixture\ngame: kh2\nassets:\n- name: 00battle.bin\n  method: binarc\n  source:\n  - name: btlv\n    type: List\n    method: listpatch\n    source:\n    - name: data/battle-levels.yml\n      type: btlv\n",
        )
        .unwrap();
        let imported = translate_checkout(
            checkout.path(),
            &Url::parse("https://example.org/team/battle-level-fixture").unwrap(),
            "0123456789abcdef",
            output.path(),
            None,
        )
        .unwrap();
        let package = moogle_mod_package::ModPackage::open(
            imported.package_path,
            &moogle_mod_package::PackageLimits::default(),
        )
        .unwrap();
        package.verify_all().unwrap();
        let moogle_domain::PatchAction::Transform(recipe) =
            package.manifest().variants[0].operations[0].action(&package.manifest().id)
        else {
            panic!("expected archive recipe");
        };
        assert_eq!(
            recipe.entries[0].selector,
            moogle_domain::ArchiveEntrySelector::Named {
                kind: 2,
                name: *b"btlv"
            }
        );
        assert!(matches!(
            &recipe.entries[0].action,
            moogle_domain::ArchiveEntryAction::ListPatch {
                kind: moogle_domain::ListPatchKind::Kh2BattleLevel,
                patches
            } if patches.len() == 1
        ));
    }

    #[test]
    fn magic_patch_becomes_a_verified_named_v2_recipe() {
        let checkout = tempfile::tempdir().unwrap();
        let output = tempfile::tempdir().unwrap();
        fs::create_dir(checkout.path().join("data")).unwrap();
        fs::write(
            checkout.path().join("data/magic.yml"),
            b"- { Id: 0, Level: 1, World: 0, Command: 99 }",
        )
        .unwrap();
        fs::write(
            checkout.path().join("mod.yml"),
            "title: Magic fixture\ngame: kh2\nassets:\n- name: 00battle.bin\n  method: binarc\n  source:\n  - name: magc\n    type: List\n    method: listpatch\n    source:\n    - name: data/magic.yml\n      type: magc\n",
        )
        .unwrap();
        let imported = translate_checkout(
            checkout.path(),
            &Url::parse("https://example.org/team/magic-fixture").unwrap(),
            "0123456789abcdef",
            output.path(),
            None,
        )
        .unwrap();
        let package = moogle_mod_package::ModPackage::open(
            imported.package_path,
            &moogle_mod_package::PackageLimits::default(),
        )
        .unwrap();
        package.verify_all().unwrap();
        let moogle_domain::PatchAction::Transform(recipe) =
            package.manifest().variants[0].operations[0].action(&package.manifest().id)
        else {
            panic!("expected archive recipe");
        };
        assert_eq!(
            recipe.entries[0].selector,
            moogle_domain::ArchiveEntrySelector::Named {
                kind: 2,
                name: *b"magc"
            }
        );
        assert!(matches!(
            &recipe.entries[0].action,
            moogle_domain::ArchiveEntryAction::ListPatch {
                kind: moogle_domain::ListPatchKind::Kh2Magic,
                patches
            } if patches.len() == 1
        ));
    }

    #[test]
    fn limit_patch_becomes_a_verified_named_v2_recipe() {
        let checkout = tempfile::tempdir().unwrap();
        let output = tempfile::tempdir().unwrap();
        fs::create_dir(checkout.path().join("data")).unwrap();
        fs::write(
            checkout.path().join("data/limits.yml"),
            b"- { Id: 1, Character: Sora, Summon: None, Group: 0, World: 0, Command: 99 }",
        )
        .unwrap();
        fs::write(
            checkout.path().join("mod.yml"),
            "title: Limit fixture\ngame: kh2\nassets:\n- name: 00battle.bin\n  method: binarc\n  source:\n  - name: limt\n    type: List\n    method: listpatch\n    source:\n    - name: data/limits.yml\n      type: limt\n",
        )
        .unwrap();
        let imported = translate_checkout(
            checkout.path(),
            &Url::parse("https://example.org/team/limit-fixture").unwrap(),
            "0123456789abcdef",
            output.path(),
            None,
        )
        .unwrap();
        assert!(
            imported
                .package_path
                .file_name()
                .unwrap()
                .to_string_lossy()
                .ends_with("-recipe50.khmod")
        );
        let package = moogle_mod_package::ModPackage::open(
            imported.package_path,
            &moogle_mod_package::PackageLimits::default(),
        )
        .unwrap();
        package.verify_all().unwrap();
        let moogle_domain::PatchAction::Transform(recipe) =
            package.manifest().variants[0].operations[0].action(&package.manifest().id)
        else {
            panic!("expected archive recipe");
        };
        assert_eq!(
            recipe.entries[0].selector,
            moogle_domain::ArchiveEntrySelector::Named {
                kind: 2,
                name: *b"limt"
            }
        );
        assert!(matches!(
            &recipe.entries[0].action,
            moogle_domain::ArchiveEntryAction::ListPatch {
                kind: moogle_domain::ListPatchKind::Kh2Limit,
                patches
            } if patches.len() == 1
        ));
    }

    #[test]
    fn voice_patch_becomes_a_verified_named_v2_recipe() {
        let checkout = tempfile::tempdir().unwrap();
        let output = tempfile::tempdir().unwrap();
        fs::create_dir(checkout.path().join("data")).unwrap();
        fs::write(
            checkout.path().join("data/voices.yml"),
            b"- { Id: 26, CharacterId: 1, Priority: 1 }",
        )
        .unwrap();
        fs::write(
            checkout.path().join("mod.yml"),
            "title: Voice fixture\ngame: kh2\nassets:\n- name: 00battle.bin\n  method: binarc\n  source:\n  - name: vtbl\n    type: List\n    method: listpatch\n    source:\n    - name: data/voices.yml\n      type: vtbl\n",
        )
        .unwrap();
        let imported = translate_checkout(
            checkout.path(),
            &Url::parse("https://example.org/team/voice-fixture").unwrap(),
            "0123456789abcdef",
            output.path(),
            None,
        )
        .unwrap();
        assert!(
            imported
                .package_path
                .file_name()
                .unwrap()
                .to_string_lossy()
                .ends_with("-recipe50.khmod")
        );
        let package = moogle_mod_package::ModPackage::open(
            imported.package_path,
            &moogle_mod_package::PackageLimits::default(),
        )
        .unwrap();
        package.verify_all().unwrap();
        let moogle_domain::PatchAction::Transform(recipe) =
            package.manifest().variants[0].operations[0].action(&package.manifest().id)
        else {
            panic!("expected archive recipe");
        };
        assert_eq!(
            recipe.entries[0].selector,
            moogle_domain::ArchiveEntrySelector::Named {
                kind: 2,
                name: *b"vtbl"
            }
        );
        assert!(matches!(
            &recipe.entries[0].action,
            moogle_domain::ArchiveEntryAction::ListPatch {
                kind: moogle_domain::ListPatchKind::Kh2Voice,
                patches
            } if patches.len() == 1
        ));
    }

    #[test]
    fn enemy_params_patch_becomes_a_verified_named_v2_recipe() {
        let checkout = tempfile::tempdir().unwrap();
        let output = tempfile::tempdir().unwrap();
        fs::create_dir(checkout.path().join("data")).unwrap();
        fs::write(
            checkout.path().join("data/enemies.yml"),
            b"- { Id: 1, Level: 20, FireWeakness: 150 }",
        )
        .unwrap();
        fs::write(
            checkout.path().join("mod.yml"),
            "title: Enemy fixture\ngame: kh2\nassets:\n- name: 00battle.bin\n  method: binarc\n  source:\n  - name: enmp\n    type: List\n    method: listpatch\n    source:\n    - name: data/enemies.yml\n      type: enmp\n",
        )
        .unwrap();
        let imported = translate_checkout(
            checkout.path(),
            &Url::parse("https://example.org/team/enemy-fixture").unwrap(),
            "0123456789abcdef",
            output.path(),
            None,
        )
        .unwrap();
        assert!(
            imported
                .package_path
                .file_name()
                .unwrap()
                .to_string_lossy()
                .ends_with("-recipe50.khmod")
        );
        let package = moogle_mod_package::ModPackage::open(
            imported.package_path,
            &moogle_mod_package::PackageLimits::default(),
        )
        .unwrap();
        package.verify_all().unwrap();
        let moogle_domain::PatchAction::Transform(recipe) =
            package.manifest().variants[0].operations[0].action(&package.manifest().id)
        else {
            panic!("expected archive recipe");
        };
        assert_eq!(
            recipe.entries[0].selector,
            moogle_domain::ArchiveEntrySelector::Named {
                kind: 2,
                name: *b"enmp"
            }
        );
        assert!(matches!(
            &recipe.entries[0].action,
            moogle_domain::ArchiveEntryAction::ListPatch {
                kind: moogle_domain::ListPatchKind::Kh2EnemyParams,
                patches
            } if patches.len() == 1
        ));
    }

    #[test]
    fn attack_params_patch_becomes_a_verified_named_v2_recipe() {
        let checkout = tempfile::tempdir().unwrap();
        let output = tempfile::tempdir().unwrap();
        fs::create_dir(checkout.path().join("data")).unwrap();
        fs::write(
            checkout.path().join("data/attacks.yml"),
            b"- { Id: 10, SubId: 3, Power: 500 }",
        )
        .unwrap();
        fs::write(
            checkout.path().join("mod.yml"),
            "title: Attack fixture\ngame: kh2\nassets:\n- name: 00battle.bin\n  method: binarc\n  source:\n  - name: atkp\n    type: List\n    method: listpatch\n    source:\n    - name: data/attacks.yml\n      type: atkp\n",
        )
        .unwrap();
        let imported = translate_checkout(
            checkout.path(),
            &Url::parse("https://example.org/team/attack-fixture").unwrap(),
            "0123456789abcdef",
            output.path(),
            None,
        )
        .unwrap();
        assert!(
            imported
                .package_path
                .file_name()
                .unwrap()
                .to_string_lossy()
                .ends_with("-recipe50.khmod")
        );
        let package = moogle_mod_package::ModPackage::open(
            imported.package_path,
            &moogle_mod_package::PackageLimits::default(),
        )
        .unwrap();
        package.verify_all().unwrap();
        let moogle_domain::PatchAction::Transform(recipe) =
            package.manifest().variants[0].operations[0].action(&package.manifest().id)
        else {
            panic!("expected archive recipe");
        };
        assert_eq!(
            recipe.entries[0].selector,
            moogle_domain::ArchiveEntrySelector::Named {
                kind: 2,
                name: *b"atkp"
            }
        );
        assert!(matches!(
            &recipe.entries[0].action,
            moogle_domain::ArchiveEntryAction::ListPatch {
                kind: moogle_domain::ListPatchKind::Kh2AttackParams,
                patches
            } if patches.len() == 1
        ));
    }

    #[test]
    fn sound_info_patch_becomes_a_verified_named_v2_recipe() {
        let checkout = tempfile::tempdir().unwrap();
        let output = tempfile::tempdir().unwrap();
        fs::create_dir(checkout.path().join("data")).unwrap();
        fs::write(
            checkout.path().join("data/sound.yml"),
            b"- { Index: 0, Reverb: -1, Rate: 25 }",
        )
        .unwrap();
        fs::write(
            checkout.path().join("mod.yml"),
            "title: Sound fixture\ngame: kh2\nassets:\n- name: 12soundinfo.bar\n  method: binarc\n  source:\n  - name: zz\n    type: List\n    method: listpatch\n    source:\n    - name: data/sound.yml\n      type: soundinfo\n",
        )
        .unwrap();
        let imported = translate_checkout(
            checkout.path(),
            &Url::parse("https://example.org/team/sound-fixture").unwrap(),
            "0123456789abcdef",
            output.path(),
            None,
        )
        .unwrap();
        assert!(
            imported
                .package_path
                .file_name()
                .unwrap()
                .to_string_lossy()
                .ends_with("-recipe50.khmod")
        );
        let package = moogle_mod_package::ModPackage::open(
            imported.package_path,
            &moogle_mod_package::PackageLimits::default(),
        )
        .unwrap();
        package.verify_all().unwrap();
        let moogle_domain::PatchAction::Transform(recipe) =
            package.manifest().variants[0].operations[0].action(&package.manifest().id)
        else {
            panic!("expected archive recipe");
        };
        assert_eq!(
            recipe.entries[0].selector,
            moogle_domain::ArchiveEntrySelector::Named {
                kind: 2,
                name: *b"zz\0\0"
            }
        );
        assert!(matches!(
            &recipe.entries[0].action,
            moogle_domain::ArchiveEntryAction::ListPatch {
                kind: moogle_domain::ListPatchKind::Kh2SoundInfo,
                patches
            } if patches.len() == 1
        ));
    }

    #[test]
    fn went_patch_becomes_a_verified_named_v2_recipe() {
        let checkout = tempfile::tempdir().unwrap();
        let output = tempfile::tempdir().unwrap();
        fs::create_dir(checkout.path().join("data")).unwrap();
        fs::write(
            checkout.path().join("data/went.yml"),
            b"Sora:\n  0: 84\n  1: 85\n",
        )
        .unwrap();
        fs::write(
            checkout.path().join("mod.yml"),
            "title: Weapon fixture\ngame: kh2\nassets:\n- name: 03system.bin\n  method: binarc\n  source:\n  - name: went\n    type: List\n    method: listpatch\n    source:\n    - name: data/went.yml\n      type: went\n",
        )
        .unwrap();
        let imported = translate_checkout(
            checkout.path(),
            &Url::parse("https://example.org/team/weapon-fixture").unwrap(),
            "0123456789abcdef",
            output.path(),
            None,
        )
        .unwrap();
        assert!(
            imported
                .package_path
                .file_name()
                .unwrap()
                .to_string_lossy()
                .ends_with("-recipe50.khmod")
        );
        let package = moogle_mod_package::ModPackage::open(
            imported.package_path,
            &moogle_mod_package::PackageLimits::default(),
        )
        .unwrap();
        package.verify_all().unwrap();
        let moogle_domain::PatchAction::Transform(recipe) =
            package.manifest().variants[0].operations[0].action(&package.manifest().id)
        else {
            panic!("expected archive recipe");
        };
        assert_eq!(
            recipe.entries[0].selector,
            moogle_domain::ArchiveEntrySelector::Named {
                kind: 2,
                name: *b"went"
            }
        );
        assert!(matches!(
            &recipe.entries[0].action,
            moogle_domain::ArchiveEntryAction::ListPatch {
                kind: moogle_domain::ListPatchKind::Kh2Went,
                patches
            } if patches.len() == 1
        ));
    }

    #[test]
    fn member_patch_becomes_a_verified_named_v2_recipe() {
        let checkout = tempfile::tempdir().unwrap();
        let output = tempfile::tempdir().unwrap();
        fs::create_dir(checkout.path().join("data")).unwrap();
        fs::write(
            checkout.path().join("data/member.yml"),
            b"MemberIndices:\n  - Index: 0\n    Player: 1\n    Friend1: 2\n    Friend2: 3\n    FriendWorld: 4\n",
        )
        .unwrap();
        fs::write(
            checkout.path().join("mod.yml"),
            "title: Member fixture\ngame: kh2\nassets:\n- name: 03system.bin\n  method: binarc\n  source:\n  - name: memt\n    type: List\n    method: listpatch\n    source:\n    - name: data/member.yml\n      type: memt\n",
        )
        .unwrap();
        let imported = translate_checkout(
            checkout.path(),
            &Url::parse("https://example.org/team/member-fixture").unwrap(),
            "0123456789abcdef",
            output.path(),
            None,
        )
        .unwrap();
        let package = moogle_mod_package::ModPackage::open(
            imported.package_path,
            &moogle_mod_package::PackageLimits::default(),
        )
        .unwrap();
        package.verify_all().unwrap();
        let moogle_domain::PatchAction::Transform(recipe) =
            package.manifest().variants[0].operations[0].action(&package.manifest().id)
        else {
            panic!("expected archive recipe");
        };
        assert_eq!(
            recipe.entries[0].selector,
            moogle_domain::ArchiveEntrySelector::Named {
                kind: 2,
                name: *b"memt"
            }
        );
        assert!(matches!(
            &recipe.entries[0].action,
            moogle_domain::ArchiveEntryAction::ListPatch {
                kind: moogle_domain::ListPatchKind::Kh2Member,
                patches
            } if patches.len() == 1
        ));
    }

    #[test]
    fn area_info_patch_becomes_a_verified_named_v2_recipe() {
        let checkout = tempfile::tempdir().unwrap();
        let output = tempfile::tempdir().unwrap();
        fs::create_dir(checkout.path().join("data")).unwrap();
        fs::write(
            checkout.path().join("data/arif.yml"),
            b"End of Sea:\n  0:\n    Voice: 7\n",
        )
        .unwrap();
        fs::write(
            checkout.path().join("mod.yml"),
            "title: Area info fixture\ngame: kh2\nassets:\n- name: 03system.bin\n  method: binarc\n  source:\n  - name: arif\n    type: List\n    method: listpatch\n    source:\n    - name: data/arif.yml\n      type: arif\n",
        )
        .unwrap();
        let imported = translate_checkout(
            checkout.path(),
            &Url::parse("https://example.org/team/area-info-fixture").unwrap(),
            "0123456789abcdef",
            output.path(),
            None,
        )
        .unwrap();
        let package = moogle_mod_package::ModPackage::open(
            imported.package_path,
            &moogle_mod_package::PackageLimits::default(),
        )
        .unwrap();
        package.verify_all().unwrap();
        let moogle_domain::PatchAction::Transform(recipe) =
            package.manifest().variants[0].operations[0].action(&package.manifest().id)
        else {
            panic!("expected archive recipe");
        };
        assert_eq!(
            recipe.entries[0].selector,
            moogle_domain::ArchiveEntrySelector::Named {
                kind: 2,
                name: *b"arif"
            }
        );
        assert!(matches!(
            &recipe.entries[0].action,
            moogle_domain::ArchiveEntryAction::ListPatch {
                kind: moogle_domain::ListPatchKind::Kh2AreaInfo,
                patches
            } if patches.len() == 1
        ));
    }

    #[test]
    fn place_patch_becomes_a_verified_world_entry_recipe() {
        let checkout = tempfile::tempdir().unwrap();
        let output = tempfile::tempdir().unwrap();
        fs::create_dir(checkout.path().join("data")).unwrap();
        fs::write(
            checkout.path().join("data/place.yml"),
            b"- Index: 0\n  MessageId: 1234\n  Padding: 0\n",
        )
        .unwrap();
        fs::write(
            checkout.path().join("mod.yml"),
            "title: Place fixture\ngame: kh2\nassets:\n- name: msg/us/place.bin\n  method: binarc\n  source:\n  - name: al\n    type: List\n    method: listpatch\n    source:\n    - name: data/place.yml\n      type: place\n",
        )
        .unwrap();
        let imported = translate_checkout(
            checkout.path(),
            &Url::parse("https://example.org/team/place-fixture").unwrap(),
            "0123456789abcdef",
            output.path(),
            None,
        )
        .unwrap();
        let package = moogle_mod_package::ModPackage::open(
            imported.package_path,
            &moogle_mod_package::PackageLimits::default(),
        )
        .unwrap();
        package.verify_all().unwrap();
        let moogle_domain::PatchAction::Transform(recipe) =
            package.manifest().variants[0].operations[0].action(&package.manifest().id)
        else {
            panic!("expected archive recipe");
        };
        assert_eq!(
            recipe.entries[0].selector,
            moogle_domain::ArchiveEntrySelector::Named {
                kind: 2,
                name: *b"al\0\0"
            }
        );
        assert!(matches!(
            &recipe.entries[0].action,
            moogle_domain::ArchiveEntryAction::ListPatch {
                kind: moogle_domain::ListPatchKind::Kh2Place,
                patches
            } if patches.len() == 1
        ));
    }

    #[test]
    fn synthesis_patch_becomes_a_verified_ordered_v2_recipe() {
        let checkout = tempfile::tempdir().unwrap();
        let output = tempfile::tempdir().unwrap();
        fs::create_dir(checkout.path().join("data")).unwrap();
        fs::write(
            checkout.path().join("data/z-first.yml"),
            b"- { Id: 1, Item: 100 }",
        )
        .unwrap();
        fs::write(
            checkout.path().join("data/a-second.yml"),
            b"- { Id: 1, Item: 200 }",
        )
        .unwrap();
        fs::write(
            checkout.path().join("mod.yml"),
            "title: Synthesis fixture\ngame: kh2\nassets:\n- name: mixdata.bar\n  method: binarc\n  source:\n  - name: reci\n    type: Synthesis\n    method: synthpatch\n    source:\n    - name: data/z-first.yml\n      type: recipe\n    - name: data/a-second.yml\n      type: recipe\n",
        )
        .unwrap();
        let imported = translate_checkout(
            checkout.path(),
            &Url::parse("https://example.org/team/synthesis-fixture").unwrap(),
            "0123456789abcdef",
            output.path(),
            None,
        )
        .unwrap();
        assert!(
            imported
                .package_path
                .file_name()
                .unwrap()
                .to_string_lossy()
                .ends_with("-recipe50.khmod")
        );
        let package = moogle_mod_package::ModPackage::open(
            imported.package_path,
            &moogle_mod_package::PackageLimits::default(),
        )
        .unwrap();
        package.verify_all().unwrap();
        let moogle_domain::PatchAction::Transform(recipe) =
            package.manifest().variants[0].operations[0].action(&package.manifest().id)
        else {
            panic!("expected archive recipe");
        };
        assert_eq!(
            recipe.entries[0].selector,
            moogle_domain::ArchiveEntrySelector::Named {
                kind: 45,
                name: *b"reci"
            }
        );
        assert!(matches!(
            &recipe.entries[0].action,
            moogle_domain::ArchiveEntryAction::ListPatch {
                kind: moogle_domain::ListPatchKind::Kh2SynthesisRecipe,
                patches
            } if patches.len() == 2
                && patches[0].path.as_str() > patches[1].path.as_str()
        ));
    }

    #[test]
    fn root_synthesis_patch_becomes_a_verified_ordered_v2_operation() {
        let checkout = tempfile::tempdir().unwrap();
        let output = tempfile::tempdir().unwrap();
        fs::create_dir(checkout.path().join("data")).unwrap();
        fs::write(
            checkout.path().join("data/z-first.yml"),
            b"- { Id: 7, Item: 100 }\n",
        )
        .unwrap();
        fs::write(
            checkout.path().join("data/a-second.yml"),
            b"- { Id: 7, Item: 200 }\n",
        )
        .unwrap();
        fs::write(
            checkout.path().join("mod.yml"),
            "title: Root synthesis fixture\ngame: kh2\nassets:\n- name: synthesis.bin\n  method: synthpatch\n  source:\n  - name: data/z-first.yml\n    type: recipe\n  - name: data/a-second.yml\n    type: recipe\n",
        )
        .unwrap();
        let imported = translate_checkout(
            checkout.path(),
            &Url::parse("https://example.org/team/root-synthesis-fixture").unwrap(),
            "0123456789abcdef",
            output.path(),
            None,
        )
        .unwrap();
        let package = moogle_mod_package::ModPackage::open(
            imported.package_path,
            &moogle_mod_package::PackageLimits::default(),
        )
        .unwrap();
        package.verify_all().unwrap();
        let moogle_domain::PatchAction::ListPatch { kind, patches } =
            package.manifest().variants[0].operations[0].action(&package.manifest().id)
        else {
            panic!("expected ordered root synthesis patches");
        };
        assert_eq!(kind, moogle_domain::ListPatchKind::Kh2SynthesisRecipe);
        assert_eq!(patches.len(), 2);
        assert!(patches[0].path.as_str() > patches[1].path.as_str());
    }

    #[test]
    fn kh1_ard_resource_patch_becomes_a_verified_ordered_v2_operation() {
        let checkout = tempfile::tempdir().unwrap();
        let output = tempfile::tempdir().unwrap();
        fs::create_dir(checkout.path().join("data")).unwrap();
        fs::write(checkout.path().join("data/z-first.yml"), b"0: first.mdls\n").unwrap();
        fs::write(
            checkout.path().join("data/a-second.yml"),
            b"0: second.mdls\n",
        )
        .unwrap();
        fs::write(
            checkout.path().join("mod.yml"),
            "title: Resource fixture\ngame: kh1\nassets:\n- name: room.ard\n  method: kh1ardresource\n  source:\n  - name: data/z-first.yml\n  - name: data/a-second.yml\n",
        )
        .unwrap();
        let imported = translate_checkout(
            checkout.path(),
            &Url::parse("https://example.org/team/resource-fixture").unwrap(),
            "0123456789abcdef",
            output.path(),
            None,
        )
        .unwrap();
        assert!(
            imported
                .package_path
                .file_name()
                .unwrap()
                .to_string_lossy()
                .ends_with("-recipe50.khmod")
        );
        let package = moogle_mod_package::ModPackage::open(
            imported.package_path,
            &moogle_mod_package::PackageLimits::default(),
        )
        .unwrap();
        package.verify_all().unwrap();
        let moogle_domain::PatchAction::ListPatch { kind, patches } =
            package.manifest().variants[0].operations[0].action(&package.manifest().id)
        else {
            panic!("expected ordered root list patches");
        };
        assert_eq!(kind, moogle_domain::ListPatchKind::Kh1ArdResource);
        assert_eq!(patches.len(), 2);
        assert!(patches[0].path.as_str() > patches[1].path.as_str());
    }

    #[test]
    fn system_params_patch_becomes_a_verified_nested_v2_recipe() {
        let checkout = tempfile::tempdir().unwrap();
        let output = tempfile::tempdir().unwrap();
        fs::create_dir(checkout.path().join("data")).unwrap();
        fs::write(
            checkout.path().join("data/system.yml"),
            b"CeilingStop: 1.5\nDefenseMasterRatio: 4\n",
        )
        .unwrap();
        fs::write(
            checkout.path().join("mod.yml"),
            "title: System fixture\ngame: kh2\nassets:\n- name: 03system.bin\n  method: binarc\n  source:\n  - name: pref\n    type: Binary\n    method: binarc\n    source:\n    - name: sstm\n      type: List\n      method: listpatch\n      source:\n      - name: data/system.yml\n        type: sstm\n",
        )
        .unwrap();
        let imported = translate_checkout(
            checkout.path(),
            &Url::parse("https://example.org/team/system-fixture").unwrap(),
            "0123456789abcdef",
            output.path(),
            None,
        )
        .unwrap();
        assert!(
            imported
                .package_path
                .file_name()
                .unwrap()
                .to_string_lossy()
                .ends_with("-recipe50.khmod")
        );
        let package = moogle_mod_package::ModPackage::open(
            imported.package_path,
            &moogle_mod_package::PackageLimits::default(),
        )
        .unwrap();
        package.verify_all().unwrap();
        let moogle_domain::PatchAction::Transform(recipe) =
            package.manifest().variants[0].operations[0].action(&package.manifest().id)
        else {
            panic!("expected outer archive recipe");
        };
        assert_eq!(
            recipe.entries[0].selector,
            moogle_domain::ArchiveEntrySelector::Named {
                kind: 1,
                name: *b"pref"
            }
        );
        let moogle_domain::ArchiveEntryAction::Transform(nested) = &recipe.entries[0].action else {
            panic!("expected nested archive recipe");
        };
        assert_eq!(
            nested.entries[0].selector,
            moogle_domain::ArchiveEntrySelector::Named {
                kind: 2,
                name: *b"sstm"
            }
        );
        assert!(matches!(
            &nested.entries[0].action,
            moogle_domain::ArchiveEntryAction::ListPatch {
                kind: moogle_domain::ListPatchKind::Kh2SystemParams,
                patches
            } if patches.len() == 1
        ));
    }

    #[test]
    fn fmab_patch_becomes_a_verified_nested_v2_recipe() {
        let checkout = tempfile::tempdir().unwrap();
        let output = tempfile::tempdir().unwrap();
        fs::create_dir(checkout.path().join("data")).unwrap();
        fs::write(
            checkout.path().join("data/fmab.yml"),
            b"- HighJumpHeight: 178\n  AirDodgeHeight: 86\n",
        )
        .unwrap();
        fs::write(
            checkout.path().join("mod.yml"),
            "title: Movement fixture\ngame: kh2\nassets:\n- name: 03system.bin\n  method: binarc\n  source:\n  - name: pref\n    type: Binary\n    method: binarc\n    source:\n    - name: fmab\n      type: List\n      method: listpatch\n      source:\n      - name: data/fmab.yml\n        type: fmab\n",
        )
        .unwrap();
        let imported = translate_checkout(
            checkout.path(),
            &Url::parse("https://example.org/team/movement-fixture").unwrap(),
            "0123456789abcdef",
            output.path(),
            None,
        )
        .unwrap();
        let package = moogle_mod_package::ModPackage::open(
            imported.package_path,
            &moogle_mod_package::PackageLimits::default(),
        )
        .unwrap();
        package.verify_all().unwrap();
        let moogle_domain::PatchAction::Transform(recipe) =
            package.manifest().variants[0].operations[0].action(&package.manifest().id)
        else {
            panic!("expected outer archive recipe");
        };
        assert_eq!(
            recipe.entries[0].selector,
            moogle_domain::ArchiveEntrySelector::Named {
                kind: 1,
                name: *b"pref"
            }
        );
        let moogle_domain::ArchiveEntryAction::Transform(nested) = &recipe.entries[0].action else {
            panic!("expected nested archive recipe");
        };
        assert_eq!(
            nested.entries[0].selector,
            moogle_domain::ArchiveEntrySelector::Named {
                kind: 2,
                name: *b"fmab"
            }
        );
        assert!(matches!(
            &nested.entries[0].action,
            moogle_domain::ArchiveEntryAction::ListPatch {
                kind: moogle_domain::ListPatchKind::Kh2Fmab,
                patches
            } if patches.len() == 1
        ));
    }

    #[test]
    fn party_params_patch_becomes_a_verified_nested_v2_recipe() {
        let checkout = tempfile::tempdir().unwrap();
        let output = tempfile::tempdir().unwrap();
        fs::create_dir(checkout.path().join("data")).unwrap();
        fs::write(
            checkout.path().join("data/prty.yml"),
            b"Sora:\n  WalkSpeed: 5.5\n",
        )
        .unwrap();
        fs::write(
            checkout.path().join("mod.yml"),
            "title: Party fixture\ngame: kh2\nassets:\n- name: 03system.bin\n  method: binarc\n  source:\n  - name: pref\n    type: Binary\n    method: binarc\n    source:\n    - name: prty\n      type: List\n      method: listpatch\n      source:\n      - name: data/prty.yml\n        type: prty\n",
        )
        .unwrap();
        let imported = translate_checkout(
            checkout.path(),
            &Url::parse("https://example.org/team/party-fixture").unwrap(),
            "0123456789abcdef",
            output.path(),
            None,
        )
        .unwrap();
        let package = moogle_mod_package::ModPackage::open(
            imported.package_path,
            &moogle_mod_package::PackageLimits::default(),
        )
        .unwrap();
        package.verify_all().unwrap();
        let moogle_domain::PatchAction::Transform(recipe) =
            package.manifest().variants[0].operations[0].action(&package.manifest().id)
        else {
            panic!("expected outer archive recipe");
        };
        assert_eq!(
            recipe.entries[0].selector,
            moogle_domain::ArchiveEntrySelector::Named {
                kind: 1,
                name: *b"pref"
            }
        );
        let moogle_domain::ArchiveEntryAction::Transform(nested) = &recipe.entries[0].action else {
            panic!("expected nested archive recipe");
        };
        assert_eq!(
            nested.entries[0].selector,
            moogle_domain::ArchiveEntrySelector::Named {
                kind: 2,
                name: *b"prty"
            }
        );
        assert!(matches!(
            &nested.entries[0].action,
            moogle_domain::ArchiveEntryAction::ListPatch {
                kind: moogle_domain::ListPatchKind::Kh2PartyParams,
                patches
            } if patches.len() == 1
        ));
    }

    #[test]
    fn player_params_patch_becomes_a_verified_v2_recipe() {
        let checkout = tempfile::tempdir().unwrap();
        let output = tempfile::tempdir().unwrap();
        fs::create_dir(checkout.path().join("data")).unwrap();
        fs::write(
            checkout.path().join("data/plrp.yml"),
            b"- { Id: 7, Character: 1, Ap: 200 }",
        )
        .unwrap();
        fs::write(
            checkout.path().join("mod.yml"),
            "title: Player fixture\ngame: kh2\nassets:\n- name: 00battle.bin\n  method: binarc\n  source:\n  - name: plrp\n    type: List\n    method: listpatch\n    source:\n    - name: data/plrp.yml\n      type: plrp\n",
        )
        .unwrap();
        let imported = translate_checkout(
            checkout.path(),
            &Url::parse("https://example.org/team/player-fixture").unwrap(),
            "0123456789abcdef",
            output.path(),
            None,
        )
        .unwrap();
        let package = moogle_mod_package::ModPackage::open(
            imported.package_path,
            &moogle_mod_package::PackageLimits::default(),
        )
        .unwrap();
        package.verify_all().unwrap();
        let moogle_domain::PatchAction::Transform(recipe) =
            package.manifest().variants[0].operations[0].action(&package.manifest().id)
        else {
            panic!("expected archive recipe");
        };
        assert_eq!(
            recipe.entries[0].selector,
            moogle_domain::ArchiveEntrySelector::Named {
                kind: 2,
                name: *b"plrp"
            }
        );
        assert!(matches!(
            &recipe.entries[0].action,
            moogle_domain::ArchiveEntryAction::ListPatch {
                kind: moogle_domain::ListPatchKind::Kh2PlayerParams,
                patches
            } if patches.len() == 1
        ));
    }

    #[test]
    fn root_object_entry_patch_becomes_a_verified_v2_operation() {
        let checkout = tempfile::tempdir().unwrap();
        let output = tempfile::tempdir().unwrap();
        fs::create_dir(checkout.path().join("data")).unwrap();
        fs::write(
            checkout.path().join("data/objects.yml"),
            b"1: { ModelName: CHANGED }",
        )
        .unwrap();
        fs::write(
            checkout.path().join("mod.yml"),
            "title: Object fixture\ngame: kh2\nassets:\n- name: 00objentry.bin\n  method: listpatch\n  source:\n  - name: data/objects.yml\n    type: objentry\n",
        )
        .unwrap();
        let imported = translate_checkout(
            checkout.path(),
            &Url::parse("https://example.org/team/object-fixture").unwrap(),
            "0123456789abcdef",
            output.path(),
            None,
        )
        .unwrap();
        let package = moogle_mod_package::ModPackage::open(
            imported.package_path,
            &moogle_mod_package::PackageLimits::default(),
        )
        .unwrap();
        package.verify_all().unwrap();
        assert_eq!(package.manifest().format_version, 2);
        assert!(matches!(
            package.manifest().variants[0].operations[0].action(&package.manifest().id),
            moogle_domain::PatchAction::ListPatch {
                kind: moogle_domain::ListPatchKind::Kh2ObjectEntry,
                patches
            } if patches.len() == 1
        ));
    }

    #[test]
    fn root_object_entry_patch_preserves_multiple_source_order() {
        let checkout = tempfile::tempdir().unwrap();
        let output = tempfile::tempdir().unwrap();
        fs::create_dir(checkout.path().join("data")).unwrap();
        fs::write(
            checkout.path().join("data/z-first.yml"),
            b"1: { ModelName: FIRST }",
        )
        .unwrap();
        fs::write(
            checkout.path().join("data/a-second.yml"),
            b"1: { ModelName: SECOND }",
        )
        .unwrap();
        fs::write(
            checkout.path().join("mod.yml"),
            "title: Ordered object fixture\ngame: kh2\nassets:\n- name: 00objentry.bin\n  method: listpatch\n  source:\n  - name: data/z-first.yml\n    type: objentry\n  - name: data/a-second.yml\n    type: objentry\n",
        )
        .unwrap();
        let imported = translate_checkout(
            checkout.path(),
            &Url::parse("https://example.org/team/ordered-object-fixture").unwrap(),
            "0123456789abcdef",
            output.path(),
            None,
        )
        .unwrap();
        let package = moogle_mod_package::ModPackage::open(
            imported.package_path,
            &moogle_mod_package::PackageLimits::default(),
        )
        .unwrap();
        package.verify_all().unwrap();
        let moogle_domain::PatchAction::ListPatch { kind, patches } =
            package.manifest().variants[0].operations[0].action(&package.manifest().id)
        else {
            panic!("expected ordered root object patches");
        };
        assert_eq!(kind, moogle_domain::ListPatchKind::Kh2ObjectEntry);
        assert_eq!(patches.len(), 2);
        assert!(patches[0].path.as_str() > patches[1].path.as_str());
    }

    #[test]
    fn root_selection_patch_becomes_a_verified_v2_operation() {
        let checkout = tempfile::tempdir().unwrap();
        let output = tempfile::tempdir().unwrap();
        fs::create_dir(checkout.path().join("data")).unwrap();
        fs::write(
            checkout.path().join("data/selections.yml"),
            b"- Id: 1\n  ChoiceNum: 0\n  ChoiceDefault: 0\n  Choice: []\n  BaseSequence: 0\n  TitleSequence: 0\n  Information: 0\n  EntryId: 0\n  Task: 0\n  PauseMode: 0\n  Flag: 0\n  SoundPause: 0\n  Padding: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]\n",
        )
        .unwrap();
        fs::write(
            checkout.path().join("mod.yml"),
            "title: Selection fixture\ngame: kh2\nassets:\n- name: 14mission.bin\n  method: listpatch\n  source:\n  - name: data/selections.yml\n    type: slct\n",
        )
        .unwrap();
        let imported = translate_checkout(
            checkout.path(),
            &Url::parse("https://example.org/team/selection-fixture").unwrap(),
            "0123456789abcdef",
            output.path(),
            None,
        )
        .unwrap();
        let package = moogle_mod_package::ModPackage::open(
            imported.package_path,
            &moogle_mod_package::PackageLimits::default(),
        )
        .unwrap();
        package.verify_all().unwrap();
        assert_eq!(package.manifest().format_version, 2);
        assert!(matches!(
            package.manifest().variants[0].operations[0].action(&package.manifest().id),
            moogle_domain::PatchAction::ListPatch {
                kind: moogle_domain::ListPatchKind::Kh2Selection,
                patches
            } if patches.len() == 1
        ));
    }

    #[test]
    fn root_jigsaw_patch_becomes_a_verified_v2_operation() {
        let checkout = tempfile::tempdir().unwrap();
        let output = tempfile::tempdir().unwrap();
        fs::create_dir(checkout.path().join("data")).unwrap();
        fs::write(
            checkout.path().join("data/jigsaw.yml"),
            b"- Picture: Heart\n  Part: 1\n  Text: 100\n",
        )
        .unwrap();
        fs::write(
            checkout.path().join("mod.yml"),
            "title: Jigsaw fixture\ngame: kh2\nassets:\n- name: 15jigsaw.bin\n  method: listpatch\n  type: List\n  source:\n  - name: data/jigsaw.yml\n    type: jigsaw\n",
        )
        .unwrap();
        let imported = translate_checkout(
            checkout.path(),
            &Url::parse("https://example.org/team/jigsaw-fixture").unwrap(),
            "0123456789abcdef",
            output.path(),
            None,
        )
        .unwrap();
        let package = moogle_mod_package::ModPackage::open(
            imported.package_path,
            &moogle_mod_package::PackageLimits::default(),
        )
        .unwrap();
        package.verify_all().unwrap();
        assert_eq!(package.manifest().format_version, 2);
        assert!(matches!(
            package.manifest().variants[0].operations[0].action(&package.manifest().id),
            moogle_domain::PatchAction::ListPatch {
                kind: moogle_domain::ListPatchKind::Kh2Jigsaw,
                patches
            } if patches.len() == 1
        ));
    }

    #[test]
    fn local_set_patch_becomes_a_verified_positional_v2_recipe() {
        let checkout = tempfile::tempdir().unwrap();
        let output = tempfile::tempdir().unwrap();
        fs::create_dir(checkout.path().join("data")).unwrap();
        fs::write(
            checkout.path().join("data/localset.yml"),
            b"- { ProgramId: 0x1301, MapNumber: 1 }",
        )
        .unwrap();
        fs::write(
            checkout.path().join("mod.yml"),
            "title: Localset fixture\ngame: kh2\nassets:\n- name: 07localset.bin\n  type: list\n  method: binarc\n  source:\n  - index: 4\n    type: list\n    method: listpatch\n    source:\n    - name: data/localset.yml\n      type: localset\n",
        )
        .unwrap();
        let imported = translate_checkout(
            checkout.path(),
            &Url::parse("https://example.org/team/localset-fixture").unwrap(),
            "0123456789abcdef",
            output.path(),
            None,
        )
        .unwrap();
        let package = moogle_mod_package::ModPackage::open(
            imported.package_path,
            &moogle_mod_package::PackageLimits::default(),
        )
        .unwrap();
        package.verify_all().unwrap();
        let moogle_domain::PatchAction::Transform(recipe) =
            package.manifest().variants[0].operations[0].action(&package.manifest().id)
        else {
            panic!("expected archive recipe");
        };
        assert_eq!(
            recipe.entries[0].selector,
            moogle_domain::ArchiveEntrySelector::Position(4)
        );
        assert!(matches!(
            &recipe.entries[0].action,
            moogle_domain::ArchiveEntryAction::ListPatch {
                kind: moogle_domain::ListPatchKind::Kh2LocalSet,
                patches
            } if patches.len() == 1
        ));
    }

    #[test]
    fn item_patch_becomes_a_verified_named_v2_recipe() {
        let checkout = tempfile::tempdir().unwrap();
        let output = tempfile::tempdir().unwrap();
        fs::create_dir(checkout.path().join("data")).unwrap();
        fs::write(
            checkout.path().join("data/items.yml"),
            b"Items: [{ Id: 1, Name: 2 }]",
        )
        .unwrap();
        fs::write(
            checkout.path().join("mod.yml"),
            "title: Item fixture\ngame: kh2\nassets:\n- name: 03system.bin\n  method: binarc\n  source:\n  - name: item\n    type: list\n    method: listpatch\n    source:\n    - name: data/items.yml\n      type: item\n",
        )
        .unwrap();
        let imported = translate_checkout(
            checkout.path(),
            &Url::parse("https://example.org/team/item-fixture").unwrap(),
            "0123456789abcdef",
            output.path(),
            None,
        )
        .unwrap();
        let package = moogle_mod_package::ModPackage::open(
            imported.package_path,
            &moogle_mod_package::PackageLimits::default(),
        )
        .unwrap();
        package.verify_all().unwrap();
        let moogle_domain::PatchAction::Transform(recipe) =
            package.manifest().variants[0].operations[0].action(&package.manifest().id)
        else {
            panic!("expected archive recipe");
        };
        assert_eq!(
            recipe.entries[0].selector,
            moogle_domain::ArchiveEntrySelector::Named {
                kind: 2,
                name: *b"item"
            }
        );
        assert!(matches!(
            &recipe.entries[0].action,
            moogle_domain::ArchiveEntryAction::ListPatch {
                kind: moogle_domain::ListPatchKind::Kh2Item,
                patches
            } if patches.len() == 1
        ));
    }

    #[test]
    fn shop_patch_becomes_a_verified_named_v2_recipe() {
        let checkout = tempfile::tempdir().unwrap();
        let output = tempfile::tempdir().unwrap();
        fs::create_dir(checkout.path().join("data")).unwrap();
        fs::write(
            checkout.path().join("data/shop.yml"),
            b"ProductEntryHelpers: [{ ProductIndex: 0, ItemID: 67 }]\nValidProductEntryHelpers: [{ ProductIndex: 0, ItemID: 67 }]",
        )
        .unwrap();
        fs::write(
            checkout.path().join("mod.yml"),
            "title: Shop fixture\ngame: kh2\nassets:\n- name: 03system.bin\n  method: binarc\n  source:\n  - name: shop\n    type: list\n    method: listpatch\n    source:\n    - name: data/shop.yml\n      type: shop\n",
        )
        .unwrap();
        let imported = translate_checkout(
            checkout.path(),
            &Url::parse("https://example.org/team/shop-fixture").unwrap(),
            "0123456789abcdef",
            output.path(),
            None,
        )
        .unwrap();
        let package = moogle_mod_package::ModPackage::open(
            imported.package_path,
            &moogle_mod_package::PackageLimits::default(),
        )
        .unwrap();
        package.verify_all().unwrap();
        let moogle_domain::PatchAction::Transform(recipe) =
            package.manifest().variants[0].operations[0].action(&package.manifest().id)
        else {
            panic!("expected archive recipe");
        };
        assert_eq!(
            recipe.entries[0].selector,
            moogle_domain::ArchiveEntrySelector::Named {
                kind: 2,
                name: *b"shop"
            }
        );
        assert!(matches!(
            &recipe.entries[0].action,
            moogle_domain::ArchiveEntryAction::ListPatch {
                kind: moogle_domain::ListPatchKind::Kh2Shop,
                patches
            } if patches.len() == 1
        ));
    }

    #[test]
    fn libretto_patch_becomes_a_verified_named_v2_recipe() {
        let checkout = tempfile::tempdir().unwrap();
        let output = tempfile::tempdir().unwrap();
        fs::create_dir(checkout.path().join("data")).unwrap();
        fs::write(
            checkout.path().join("data/libretto.yml"),
            b"- { TalkMessageId: 0x1301, Type: 2, Contents: [{ CodeType: 1, Unknown: 1, TextId: 0x5501 }] }",
        )
        .unwrap();
        fs::write(
            checkout.path().join("mod.yml"),
            "title: Libretto fixture\ngame: kh2\nassets:\n- name: libretto-hb.bar\n  method: binarc\n  source:\n  - name: hb\n    type: list\n    method: listpatch\n    source:\n    - name: data/libretto.yml\n      type: libretto\n",
        )
        .unwrap();
        let imported = translate_checkout(
            checkout.path(),
            &Url::parse("https://example.org/team/libretto-fixture").unwrap(),
            "0123456789abcdef",
            output.path(),
            None,
        )
        .unwrap();
        let package = moogle_mod_package::ModPackage::open(
            imported.package_path,
            &moogle_mod_package::PackageLimits::default(),
        )
        .unwrap();
        package.verify_all().unwrap();
        let moogle_domain::PatchAction::Transform(recipe) =
            package.manifest().variants[0].operations[0].action(&package.manifest().id)
        else {
            panic!("expected archive recipe");
        };
        assert_eq!(
            recipe.entries[0].selector,
            moogle_domain::ArchiveEntrySelector::Named {
                kind: 2,
                name: [b'h', b'b', 0, 0]
            }
        );
        assert!(matches!(
            &recipe.entries[0].action,
            moogle_domain::ArchiveEntryAction::ListPatch {
                kind: moogle_domain::ListPatchKind::Kh2Libretto,
                patches
            } if patches.len() == 1
        ));
    }

    #[test]
    fn message_patch_becomes_a_verified_named_v2_recipe() {
        let checkout = tempfile::tempdir().unwrap();
        let output = tempfile::tempdir().unwrap();
        fs::create_dir(checkout.path().join("data")).unwrap();
        fs::write(
            checkout.path().join("data/messages.yml"),
            b"- id: 0x10\n  en: Synthetic\n",
        )
        .unwrap();
        fs::write(
            checkout.path().join("mod.yml"),
            "title: Message fixture\ngame: kh2\nassets:\n- name: msg/us/sys.bar\n  method: binarc\n  source:\n  - name: sys\n    type: list\n    method: kh2msg\n    source:\n    - name: data/messages.yml\n      language: en\n",
        )
        .unwrap();
        let imported = translate_checkout(
            checkout.path(),
            &Url::parse("https://example.org/team/message-fixture").unwrap(),
            "0123456789abcdef",
            output.path(),
            None,
        )
        .unwrap();
        let package = moogle_mod_package::ModPackage::open(
            imported.package_path,
            &moogle_mod_package::PackageLimits::default(),
        )
        .unwrap();
        package.verify_all().unwrap();
        let moogle_domain::PatchAction::Transform(recipe) =
            package.manifest().variants[0].operations[0].action(&package.manifest().id)
        else {
            panic!("expected archive recipe");
        };
        assert_eq!(
            recipe.entries[0].selector,
            moogle_domain::ArchiveEntrySelector::Named {
                kind: 2,
                name: [b's', b'y', b's', 0]
            }
        );
        assert!(matches!(
            &recipe.entries[0].action,
            moogle_domain::ArchiveEntryAction::MessagePatch {
                kind: moogle_domain::MessagePatchKind::Kh2System {
                    language: moogle_domain::MessageLanguage::English
                },
                patches
            } if patches.len() == 1
        ));
    }

    #[test]
    fn spawnpoint_becomes_a_verified_named_v2_recipe() {
        let checkout = tempfile::tempdir().unwrap();
        let output = tempfile::tempdir().unwrap();
        fs::create_dir(checkout.path().join("data")).unwrap();
        fs::write(
            checkout.path().join("data/b_40.yml"),
            b"- Type: 1\n  Id: 20\n  Entities: []\n",
        )
        .unwrap();
        fs::write(
            checkout.path().join("mod.yml"),
            "title: Spawn fixture\ngame: kh2\nassets:\n- name: ard/wi03.ard\n  method: binarc\n  source:\n  - name: b_40\n    type: AreaDataSpawn\n    method: spawnpoint\n    source:\n    - name: data/b_40.yml\n",
        )
        .unwrap();
        let imported = translate_checkout(
            checkout.path(),
            &Url::parse("https://example.org/team/spawn-fixture").unwrap(),
            "0123456789abcdef",
            output.path(),
            None,
        )
        .unwrap();
        let package = moogle_mod_package::ModPackage::open(
            imported.package_path,
            &moogle_mod_package::PackageLimits::default(),
        )
        .unwrap();
        package.verify_all().unwrap();
        let moogle_domain::PatchAction::Transform(recipe) =
            package.manifest().variants[0].operations[0].action(&package.manifest().id)
        else {
            panic!("expected archive recipe");
        };
        assert_eq!(
            recipe.entries[0].selector,
            moogle_domain::ArchiveEntrySelector::Named {
                kind: 12,
                name: *b"b_40"
            }
        );
        assert!(matches!(
            &recipe.entries[0].action,
            moogle_domain::ArchiveEntryAction::SpawnPoint { source }
                if source.size > 0 && source.path.as_str().starts_with("content/source/")
        ));
    }

    #[test]
    fn area_data_script_becomes_a_verified_ordered_v2_recipe() {
        let checkout = tempfile::tempdir().unwrap();
        let output = tempfile::tempdir().unwrap();
        fs::create_dir(checkout.path().join("scripts")).unwrap();
        fs::write(
            checkout.path().join("scripts/base.asm"),
            b"Program 1\nMapScript 3\n",
        )
        .unwrap();
        fs::write(
            checkout.path().join("scripts/override.asm"),
            b"Program 1\nMapScript 7\n",
        )
        .unwrap();
        fs::write(
            checkout.path().join("mod.yml"),
            "title: Area script fixture\ngame: kh2\nassets:\n- name: ard/us/hb01.ard\n  method: binarc\n  source:\n  - name: evt\n    type: AreaDataScript\n    method: areadatascript\n    source:\n    - name: scripts/base.asm\n    - name: scripts/override.asm\n",
        )
        .unwrap();
        let imported = translate_checkout(
            checkout.path(),
            &Url::parse("https://example.org/team/area-script-fixture").unwrap(),
            "0123456789abcdef",
            output.path(),
            None,
        )
        .unwrap();
        let package = moogle_mod_package::ModPackage::open(
            imported.package_path,
            &moogle_mod_package::PackageLimits::default(),
        )
        .unwrap();
        package.verify_all().unwrap();
        let moogle_domain::PatchAction::Transform(recipe) =
            package.manifest().variants[0].operations[0].action(&package.manifest().id)
        else {
            panic!("expected archive recipe");
        };
        assert_eq!(
            recipe.entries[0].selector,
            moogle_domain::ArchiveEntrySelector::Named {
                kind: 13,
                name: [b'e', b'v', b't', 0]
            }
        );
        assert!(matches!(
            &recipe.entries[0].action,
            moogle_domain::ArchiveEntryAction::AreaDataScript { sources }
                if sources.len() == 2
                    && sources.iter().all(|source| {
                        source.size > 0 && source.path.as_str().starts_with("content/source/")
                    })
        ));
    }

    #[test]
    fn game_selection_requires_evidence_or_an_explicit_choice() {
        assert_eq!(
            resolve_game(Some(" KH1 "), None).unwrap().0,
            "kh1-final-mix"
        );
        assert!(matches!(
            resolve_game(None, None),
            Err(ImportError::GameSelectionRequired)
        ));
        assert!(matches!(
            resolve_game(Some("unknown"), None),
            Err(ImportError::GameSelectionRequired)
        ));
        assert_eq!(
            resolve_game(None, Some("kh2-final-mix")).unwrap().0,
            "kh2-final-mix"
        );
        assert_eq!(
            resolve_game(Some("unknown"), Some("kh1-final-mix"))
                .unwrap()
                .0,
            "kh1-final-mix"
        );
        assert!(matches!(
            resolve_game(Some("kh1"), Some("kh2-final-mix")),
            Err(ImportError::GameMismatch { .. })
        ));
        assert!(resolve_game(None, Some("not-a-game")).is_err());
    }

    #[test]
    fn missing_yaml_game_is_optional_but_cannot_be_imported_silently() {
        let yaml = b"title: Example\nassets:\n- name: remastered/a.bin\n  method: copy\n  source:\n  - name: file.bin\n";
        let manifest: LegacyManifest = serde_yaml_ng::from_slice(yaml).unwrap();
        assert!(manifest.game.is_none());
        assert!(resolve_game(manifest.game.as_deref(), None).is_err());
    }

    #[test]
    fn collection_scope_requires_a_declared_member_and_preserves_optional_assets() {
        let manifest = manifest::parse(
            b"title: Collection fixture\nisCollection: true\ncollectionGames: [kh1, kh2]\nassets:\n- name: global.bin\n  method: copy\n  source:\n  - name: global-source.bin\n- name: kh1.bin\n  method: copy\n  game: kh1\n  source:\n  - name: kh1-source.bin\n- name: kh2.bin\n  method: copy\n  game: kh2\n  source:\n  - name: kh2-source.bin\n- name: optional.bin\n  method: copy\n  game: kh1\n  collectionOptional: true\n  source:\n  - name: optional-source.bin\n",
        )
        .unwrap();
        assert_eq!(
            validate_collection_scope(&manifest).unwrap().unwrap(),
            ["kh1-final-mix", "kh2-final-mix"]
        );
        assert!(matches!(
            resolve_manifest_game(&manifest, None),
            Err(ImportError::GameSelectionRequired)
        ));
        assert!(matches!(
            resolve_manifest_game(&manifest, Some("bbs")),
            Err(ImportError::CollectionGameMismatch { .. })
        ));
        let selected = select_collection_game(manifest, "kh1-final-mix").unwrap();
        assert_eq!(
            selected.target_paths(),
            [
                "global.bin".to_owned(),
                "kh1.bin".to_owned(),
                "optional.bin".to_owned(),
            ]
        );
        let assets = selected.native_assets().unwrap();
        assert_eq!(assets.len(), 3);
        assert!(assets[0].option_id.is_none());
        assert_eq!(
            assets[2].option_id.as_deref(),
            Some("collection-option-00003")
        );
    }

    #[test]
    fn collection_imports_are_verified_game_specific_packages() {
        let checkout = tempfile::tempdir().unwrap();
        let output = tempfile::tempdir().unwrap();
        fs::write(
            checkout.path().join("mod.yml"),
            "title: Collection fixture\nisCollection: true\ncollectionGames: [kh1, kh2]\nassets:\n- name: global.bin\n  method: copy\n  source:\n  - name: global-source.bin\n- name: kh1.bin\n  method: copy\n  game: kh1\n  source:\n  - name: kh1-source.bin\n- name: kh2.bin\n  method: copy\n  game: kh2\n  source:\n  - name: kh2-source.bin\n- name: optional.bin\n  method: copy\n  game: kh1\n  collectionOptional: true\n  source:\n  - name: optional-source.bin\n",
        )
        .unwrap();
        for source in [
            "global-source.bin",
            "kh1-source.bin",
            "kh2-source.bin",
            "optional-source.bin",
        ] {
            fs::write(checkout.path().join(source), source.as_bytes()).unwrap();
        }
        let url = Url::parse("https://example.org/author/collection-fixture").unwrap();
        let mut package_paths = BTreeSet::new();
        let mut package_ids = BTreeSet::new();
        for (selected, expected_specific, excluded_specific) in
            [("kh1", "kh1.bin", "kh2.bin"), ("kh2", "kh2.bin", "kh1.bin")]
        {
            let imported = translate_checkout(
                checkout.path(),
                &url,
                "0123456789abcdef",
                output.path(),
                Some(selected),
            )
            .unwrap();
            assert!(package_paths.insert(imported.package_path.clone()));
            let package = moogle_mod_package::ModPackage::open(
                imported.package_path,
                &moogle_mod_package::PackageLimits::default(),
            )
            .unwrap();
            package.verify_all().unwrap();
            assert!(package_ids.insert(package.manifest().id.to_string()));
            let variant = &package.manifest().variants[0];
            let targets = variant
                .operations
                .iter()
                .map(|operation| match operation.target() {
                    moogle_domain::AssetTarget::Path(path) => path.as_str().to_owned(),
                    other => panic!("unexpected collection target {other:?}"),
                })
                .collect::<BTreeSet<_>>();
            assert_eq!(targets.len(), 2);
            assert!(targets.contains("global.bin"));
            assert!(targets.contains(expected_specific));
            assert!(!targets.contains(excluded_specific));
            assert!(!targets.contains("optional.bin"));
            if selected == "kh1" {
                assert_eq!(package.manifest().format_version, 3);
                assert_eq!(variant.optional_groups.len(), 1);
                let optional = &variant.optional_groups[0];
                assert_eq!(optional.id, "collection-option-00003");
                assert_eq!(optional.name, "optional.bin");
                assert_eq!(optional.operations.len(), 1);
                assert!(matches!(
                    optional.operations[0].target(),
                    moogle_domain::AssetTarget::Path(path) if path.as_str() == "optional.bin"
                ));
            } else {
                assert!(variant.optional_groups.is_empty());
            }
        }
    }

    #[test]
    fn collection_only_fields_are_rejected_without_collection_semantics() {
        for yaml in [
            "title: Invalid\ncollectionGames: [kh1]\nassets:\n- name: a.bin\n  method: copy\n  source: [{ name: source.bin }]\n",
            "title: Invalid\nassets:\n- name: a.bin\n  method: copy\n  game: kh1\n  source: [{ name: source.bin }]\n",
            "title: Invalid\nassets:\n- name: a.bin\n  method: copy\n  collectionOptional: true\n  source: [{ name: source.bin }]\n",
        ] {
            let manifest = manifest::parse(yaml.as_bytes()).unwrap();
            assert!(validate_collection_scope(&manifest).is_err());
        }
    }

    #[test]
    fn explicit_game_choices_produce_distinct_verified_packages() {
        let checkout = tempfile::tempdir().unwrap();
        let output = tempfile::tempdir().unwrap();
        fs::write(checkout.path().join("mod.yml"),
            "title: Example\nassets:\n- name: remastered/a.bin\n  method: copy\n  source:\n  - name: file.bin\n").unwrap();
        fs::write(checkout.path().join("file.bin"), b"synthetic payload").unwrap();
        let url = Url::parse("https://example.org/author/mod").unwrap();
        assert!(matches!(
            translate_checkout(
                checkout.path(),
                &url,
                "0123456789abcdef",
                output.path(),
                None
            ),
            Err(ImportError::GameSelectionRequired)
        ));
        let mut paths = BTreeSet::new();
        let mut identities = BTreeSet::new();
        for game in ["kh1-final-mix", "kh2-final-mix"] {
            let imported = translate_checkout(
                checkout.path(),
                &url,
                "0123456789abcdef",
                output.path(),
                Some(game),
            )
            .unwrap();
            assert!(paths.insert(imported.package_path.clone()));
            let package = moogle_mod_package::ModPackage::open(
                &imported.package_path,
                &moogle_mod_package::PackageLimits::default(),
            )
            .unwrap();
            package.verify_all().unwrap();
            assert_eq!(package.manifest().variants[0].games[0].as_str(), game);
            assert!(identities.insert(package.manifest().id.to_string()));
        }
    }

    #[test]
    fn scripts_are_identified_and_http_auth_errors_are_actionable() {
        assert!(privileged_target("scripts/KHFMDRP.lua"));
        assert!(privileged_target("plugin.DLL"));
        assert!(!privileged_target("remastered/audio.bin"));
        assert!(matches!(
            friendly_git_error(git2::Error::from_str(
                "request failed with status code: 401"
            )),
            ImportError::RepositoryUnavailable
        ));
    }

    #[test]
    fn maps_supported_legacy_game_ids_without_an_external_runtime() {
        assert_eq!(map_game("kh1").unwrap(), ("kh1-final-mix", "pc-hd-1.5-2.5"));
        assert_eq!(
            map_game("ddd").unwrap(),
            ("kh-dream-drop-distance-hd", "pc-hd-2.8")
        );
        assert!(map_game("unknown").is_err());
    }

    #[test]
    fn rejects_unsafe_declared_paths() {
        for path in ["../secret", "/absolute", "C:/game", "a//b", "a\\b"] {
            assert!(safe_virtual_path(path).is_err(), "accepted {path}");
        }
    }

    #[test]
    fn repository_ids_are_portable_and_stable() {
        let url = Url::parse("https://codeberg.org/Author/My-Mod.git").unwrap();
        assert_eq!(repository_id(&url), "external.codeberg.org.author.my-mod");
    }

    #[test]
    fn parses_the_documented_copy_subset() {
        let yaml = b"title: Example\noriginalAuthor: Tester\ngame: kh1\ndependencies:\nassets:\n- name: remastered/a.bin\n  method: copy\n  source:\n  - name: files/a.bin\n";
        let manifest: LegacyManifest = serde_yaml_ng::from_slice(yaml).unwrap();
        assert_eq!(manifest.assets.len(), 1);
        assert_eq!(manifest.assets[0].method, "copy");
    }
}
