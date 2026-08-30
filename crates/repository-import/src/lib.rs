//! Independent importer for public, declarative OpenKH-style repositories.
//!
//! No OpenKH code or runtime is used. The translator only consumes the public
//! `mod.yml` contract documented in `docs/openkh-repository-compat.md`.

use git2::build::{CloneLocal, RepoBuilder};
use git2::{AutotagOption, FetchOptions, ProxyOptions, RemoteCallbacks, RemoteRedirect};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, ToSocketAddrs};
use std::path::{Path, PathBuf};
use tempfile::{Builder as TempBuilder, NamedTempFile};
use thiserror::Error;
use url::Url;
use zip::write::SimpleFileOptions;

const MAX_RECEIVED_BYTES: usize = 2 * 1024 * 1024 * 1024;
const MAX_OBJECTS: usize = 100_000;
const MAX_ASSETS: usize = 50_000;
const MAX_MANIFEST_BYTES: u64 = 1024 * 1024;
const MAX_SOURCE_BYTES: u64 = 4 * 1024 * 1024 * 1024;
const MAX_TOTAL_BYTES: u64 = 16 * 1024 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepositoryImport {
    pub package_path: PathBuf,
    pub commit: String,
    pub package_sha256: String,
    pub package_size: u64,
    pub reused: bool,
}

#[derive(Debug, Error)]
pub enum ImportError {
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
    #[error("El mod.yml supera el límite de 1 MiB")]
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
    #[error("El juego OpenKH '{0}' todavía no tiene una equivalencia declarada")]
    UnsupportedGame(String),
    #[error("Error al leer o crear el paquete: {0}")]
    Io(#[from] io::Error),
    #[error("No se pudo crear el paquete ZIP: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error("No se pudo serializar el paquete: {0}")]
    Toml(#[from] toml::ser::Error),
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct OpenKhManifest {
    title: String,
    #[serde(default)]
    original_author: Option<String>,
    #[serde(default)]
    description: Option<String>,
    game: String,
    #[serde(default)]
    dependencies: Option<serde_yaml_ng::Value>,
    assets: Vec<OpenKhAsset>,
}

#[derive(Debug, Deserialize)]
struct OpenKhAsset {
    name: String,
    method: String,
    source: Vec<OpenKhSource>,
}

#[derive(Debug, Deserialize)]
struct OpenKhSource {
    name: String,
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
    variants: Vec<PackageVariant>,
}

#[derive(Debug, Serialize)]
struct PackageVariant {
    id: String,
    games: Vec<String>,
    editions: Vec<String>,
    operations: Vec<PackageOperation>,
}

#[derive(Debug, Serialize)]
struct PackageOperation {
    kind: &'static str,
    target: PackageTarget,
    source: String,
    size: u64,
    sha256: String,
}

#[derive(Debug, Serialize)]
struct PackageTarget {
    path: String,
}

#[derive(Debug, Clone)]
struct SourceInfo {
    repository_path: String,
    package_path: String,
    size: u64,
    sha256: String,
}

/// Clones a public HTTPS repository into app-owned temporary storage and
/// translates a supported `mod.yml` into a verified-input `.khmod` archive.
pub fn import_repository(
    input: &str,
    staging_dir: &Path,
    packages_dir: &Path,
) -> Result<RepositoryImport, ImportError> {
    let url = review_repository_url(input)?;
    fs::create_dir_all(staging_dir)?;
    fs::create_dir_all(packages_dir)?;
    let checkout = TempBuilder::new()
        .prefix("repository-")
        .tempdir_in(staging_dir)?;

    let limit_exceeded = Cell::new(false);
    let mut callbacks = RemoteCallbacks::new();
    callbacks.transfer_progress(|progress| {
        let within_limits = progress.received_bytes() <= MAX_RECEIVED_BYTES
            && progress.total_objects() <= MAX_OBJECTS;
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
    let cloned = RepoBuilder::new()
        .clone_local(CloneLocal::None)
        .fetch_options(fetch)
        .clone(url.as_str(), checkout.path());
    if limit_exceeded.get() {
        return Err(ImportError::TooLarge);
    }
    let repository = cloned?;
    let commit = repository.head()?.peel_to_commit()?.id().to_string();
    if checkout.path().join(".gitmodules").exists() {
        return Err(ImportError::Submodules);
    }
    translate_checkout(checkout.path(), &url, &commit, packages_dir)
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
) -> Result<RepositoryImport, ImportError> {
    let manifest_path = root.join("mod.yml");
    let metadata = fs::metadata(&manifest_path).map_err(|error| {
        if error.kind() == io::ErrorKind::NotFound {
            ImportError::MissingManifest
        } else {
            ImportError::Io(error)
        }
    })?;
    if metadata.len() > MAX_MANIFEST_BYTES {
        return Err(ImportError::ManifestTooLarge);
    }
    let manifest_bytes = fs::read(&manifest_path)?;
    let manifest: OpenKhManifest = serde_yaml_ng::from_slice(&manifest_bytes)
        .map_err(|error| ImportError::Manifest(error.to_string()))?;
    validate_text("title", &manifest.title)?;
    if manifest.assets.is_empty() || manifest.assets.len() > MAX_ASSETS {
        return Err(ImportError::TooLarge);
    }
    if manifest.dependencies.as_ref().is_some_and(has_dependencies) {
        return Err(ImportError::Manifest(
            "las dependencias de OpenKH aún no pueden traducirse de forma segura".to_owned(),
        ));
    }
    let (game, edition) = map_game(&manifest.game)?;
    let root = root.canonicalize()?;
    let mut sources = BTreeMap::<String, SourceInfo>::new();
    let mut casefolded = BTreeSet::new();
    let mut total_size = 0_u64;
    for asset in &manifest.assets {
        if asset.method != "copy" {
            return Err(ImportError::UnsupportedMethod(asset.method.clone()));
        }
        safe_virtual_path(&asset.name)?;
        if asset.source.len() != 1 {
            return Err(ImportError::InvalidSourceCount(asset.name.clone()));
        }
        let source = &asset.source[0].name;
        safe_virtual_path(source)?;
        if sources.contains_key(source) {
            continue;
        }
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
        if !canonical.starts_with(&root) {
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
        let package_path = format!("content/openkh/{:08}.bin", sources.len());
        sources.insert(
            source.clone(),
            SourceInfo {
                repository_path: source.clone(),
                package_path,
                size: file_metadata.len(),
                sha256,
            },
        );
    }

    let operations = manifest
        .assets
        .iter()
        .map(|asset| {
            let source = &sources[&asset.source[0].name];
            PackageOperation {
                kind: "replace",
                target: PackageTarget {
                    path: asset.name.clone(),
                },
                source: source.package_path.clone(),
                size: source.size,
                sha256: source.sha256.clone(),
            }
        })
        .collect();
    let repository_id = repository_id(url);
    let short_commit = &commit[..commit.len().min(12)];
    let package_manifest = PackageManifest {
        format_version: 1,
        id: repository_id.clone(),
        name: manifest.title,
        version: format!("0.0.0+git.{short_commit}"),
        authors: vec![
            manifest
                .original_author
                .filter(|value| !value.trim().is_empty())
                .unwrap_or_else(|| "Autor del repositorio".to_owned()),
        ],
        description: manifest.description,
        variants: vec![PackageVariant {
            id: format!("{game}-openkh-copy"),
            games: vec![game.to_owned()],
            editions: vec![edition.to_owned()],
            operations,
        }],
    };
    let toml = toml::to_string(&package_manifest)?;
    if toml.len() as u64 > MAX_MANIFEST_BYTES {
        return Err(ImportError::ManifestTooLarge);
    }
    let output = packages_dir.join(format!("{repository_id}-{short_commit}.khmod"));
    let reused = if output.exists() {
        true
    } else {
        write_package(&root, &toml, sources.values(), packages_dir, &output)?;
        false
    };
    let package_size = fs::metadata(&output)?.len();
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
        let mut file = File::open(
            root.join(
                source
                    .repository_path
                    .replace('/', std::path::MAIN_SEPARATOR_STR),
            ),
        )?;
        io::copy(&mut file, &mut archive)?;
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
            "el campo {field} no es válido"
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

fn has_dependencies(value: &serde_yaml_ng::Value) -> bool {
    match value {
        serde_yaml_ng::Value::Null => false,
        serde_yaml_ng::Value::Sequence(values) => !values.is_empty(),
        _ => true,
    }
}

fn map_game(game: &str) -> Result<(&'static str, &'static str), ImportError> {
    match game.to_ascii_lowercase().as_str() {
        "kh1" => Ok(("kh1-final-mix", "pc-hd-1.5-2.5")),
        "kh2" => Ok(("kh2-final-mix", "pc-hd-1.5-2.5")),
        "recom" | "com" => Ok(("kh-re-chain-of-memories", "pc-hd-1.5-2.5")),
        "bbs" => Ok(("kh-birth-by-sleep-final-mix", "pc-hd-1.5-2.5")),
        "ddd" => Ok(("kh-dream-drop-distance-hd", "pc-hd-2.8")),
        other => Err(ImportError::UnsupportedGame(other.to_owned())),
    }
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
    fn maps_supported_openkh_games_without_openkh_runtime() {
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
        let manifest: OpenKhManifest = serde_yaml_ng::from_slice(yaml).unwrap();
        assert_eq!(manifest.assets.len(), 1);
        assert_eq!(manifest.assets[0].method, "copy");
    }

    #[test]
    #[ignore = "requires the public network and a large third-party repository"]
    fn imports_the_real_khespmix_repository_and_verifies_the_package() {
        let storage = tempfile::tempdir().unwrap();
        let imported = import_repository(
            "https://github.com/EcosDelDoblaje/KHESPMIX",
            &storage.path().join("staging"),
            &storage.path().join("packages"),
        )
        .unwrap();
        let package = moogle_mod_package::ModPackage::open(
            &imported.package_path,
            &moogle_mod_package::PackageLimits::default(),
        )
        .unwrap();
        package.verify_all().unwrap();
        assert_eq!(package.manifest().name, "KH1SpanishMix");
        assert_eq!(package.manifest().variants[0].operations.len(), 3_079);
    }
}
