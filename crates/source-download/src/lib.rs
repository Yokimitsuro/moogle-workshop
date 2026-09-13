//! Bounded HTTPS downloads into an application-owned quarantine.
//!
//! This crate treats every remote artifact as untrusted. It never writes to a
//! game installation and it does not infer validity from a file extension.

use reqwest::Url;
use reqwest::blocking::{Client, Response};
use reqwest::redirect::Policy;
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::fs;
use std::io::{self, Read, Write};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::time::Duration;
use tempfile::NamedTempFile;
use thiserror::Error;

const MIB: u64 = 1024 * 1024;
const KHMOD_LIMIT: u64 = 8 * 1024 * MIB;
const PAK_LIMIT: u64 = 16 * 1024 * MIB;
const PCPATCH_LIMIT: u64 = 8 * 1024 * MIB;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceKind {
    Khmod,
    UnrealPak,
    Kh1PcPatch,
    Kh2PcPatch,
    ComPcPatch,
    BbsPcPatch,
    DddPcPatch,
}

impl SourceKind {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Khmod => "khmod",
            Self::UnrealPak => "unreal-pak",
            Self::Kh1PcPatch => "kh1pcpatch",
            Self::Kh2PcPatch => "kh2pcpatch",
            Self::ComPcPatch => "compcpatch",
            Self::BbsPcPatch => "bbspcpatch",
            Self::DddPcPatch => "dddpcpatch",
        }
    }

    const fn extension(self) -> &'static str {
        match self {
            Self::Khmod => "khmod",
            Self::UnrealPak => "pak",
            Self::Kh1PcPatch => "kh1pcpatch",
            Self::Kh2PcPatch => "kh2pcpatch",
            Self::ComPcPatch => "compcpatch",
            Self::BbsPcPatch => "bbspcpatch",
            Self::DddPcPatch => "dddpcpatch",
        }
    }

    const fn max_bytes(self) -> u64 {
        match self {
            Self::Khmod => KHMOD_LIMIT,
            Self::UnrealPak => PAK_LIMIT,
            Self::Kh1PcPatch
            | Self::Kh2PcPatch
            | Self::ComPcPatch
            | Self::BbsPcPatch
            | Self::DddPcPatch => PCPATCH_LIMIT,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewedSource {
    pub normalized_url: String,
    pub kind: SourceKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuarantinedSource {
    pub path: PathBuf,
    pub sha256: String,
    pub size: u64,
    pub kind: SourceKind,
    pub reused: bool,
}

#[derive(Debug, Error)]
pub enum DownloadError {
    #[error("La URL no es válida: {0}")]
    InvalidUrl(String),
    #[error("Por seguridad solo se admiten URLs HTTPS")]
    UnsupportedScheme,
    #[error("La URL no puede contener credenciales")]
    Credentials,
    #[error("Solo se admite el puerto HTTPS 443")]
    UnsupportedPort,
    #[error("La URL apunta a una red local o reservada")]
    LocalDestination,
    #[error("El formato remoto no está admitido")]
    UnsupportedFormat,
    #[error("No se pudo resolver el servidor: {0}")]
    Dns(String),
    #[error("El servidor no tiene una dirección pública segura")]
    NoPublicAddress,
    #[error("La descarga respondió con HTTP {0}")]
    HttpStatus(u16),
    #[error("La descarga supera el límite de {limit} bytes")]
    TooLarge { limit: u64 },
    #[error("Error de red: {0}")]
    Network(#[from] reqwest::Error),
    #[error("Error de almacenamiento: {0}")]
    Io(#[from] io::Error),
}

/// Performs syntax and format checks without connecting to the network.
pub fn review_source_url(input: &str) -> Result<ReviewedSource, DownloadError> {
    let mut url =
        Url::parse(input).map_err(|error| DownloadError::InvalidUrl(error.to_string()))?;
    if url.scheme() != "https" {
        return Err(DownloadError::UnsupportedScheme);
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(DownloadError::Credentials);
    }
    if url.port_or_known_default() != Some(443) {
        return Err(DownloadError::UnsupportedPort);
    }
    let raw_host = url
        .host_str()
        .ok_or_else(|| DownloadError::InvalidUrl("falta el servidor".to_owned()))?;
    let host = unbracket_host(raw_host);
    if host.eq_ignore_ascii_case("localhost") || host.to_ascii_lowercase().ends_with(".localhost") {
        return Err(DownloadError::LocalDestination);
    }
    if let Ok(ip) = host.parse::<IpAddr>()
        && !is_public_ip(ip)
    {
        return Err(DownloadError::LocalDestination);
    }

    let lower_path = url.path().to_ascii_lowercase();
    let kind = if lower_path.ends_with(".khmod") {
        SourceKind::Khmod
    } else if lower_path.ends_with(".pak") {
        SourceKind::UnrealPak
    } else if lower_path.ends_with(".kh1pcpatch") {
        SourceKind::Kh1PcPatch
    } else if lower_path.ends_with(".kh2pcpatch") {
        SourceKind::Kh2PcPatch
    } else if lower_path.ends_with(".compcpatch") {
        SourceKind::ComPcPatch
    } else if lower_path.ends_with(".bbspcpatch") {
        SourceKind::BbsPcPatch
    } else if lower_path.ends_with(".dddpcpatch") {
        SourceKind::DddPcPatch
    } else {
        return Err(DownloadError::UnsupportedFormat);
    };
    url.set_fragment(None);
    Ok(ReviewedSource {
        normalized_url: url.to_string(),
        kind,
    })
}

/// Downloads a supported direct URL into `quarantine_dir`.
///
/// Redirects and system proxies are disabled. DNS results are checked and then
/// pinned into the HTTP client to prevent a second, different resolution.
pub fn download_to_quarantine(
    input: &str,
    quarantine_dir: &Path,
) -> Result<QuarantinedSource, DownloadError> {
    download_with_progress(input, quarantine_dir, &|_, _| {})
}

pub fn download_with_progress(
    input: &str,
    quarantine_dir: &Path,
    progress: &dyn Fn(u64, Option<u64>),
) -> Result<QuarantinedSource, DownloadError> {
    let reviewed = review_source_url(input)?;
    let url = Url::parse(&reviewed.normalized_url)
        .map_err(|error| DownloadError::InvalidUrl(error.to_string()))?;
    let host = unbracket_host(url.host_str().expect("reviewed URL always has a host"));
    let addresses = resolve_public_addresses(host)?;

    let mut builder = Client::builder()
        .redirect(Policy::none())
        .no_proxy()
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(2 * 60 * 60));
    if host.parse::<IpAddr>().is_err() {
        builder = builder.resolve_to_addrs(host, &addresses);
    }
    let client = builder.build()?;
    let response = client
        .get(url)
        .header("Accept", "application/octet-stream")
        .header("User-Agent", "Moogle-Workshop/0.1")
        .send()?;
    persist_response(response, &reviewed, quarantine_dir, progress)
}

fn persist_response(
    response: Response,
    reviewed: &ReviewedSource,
    quarantine_dir: &Path,
    progress: &dyn Fn(u64, Option<u64>),
) -> Result<QuarantinedSource, DownloadError> {
    if !response.status().is_success() {
        return Err(DownloadError::HttpStatus(response.status().as_u16()));
    }
    if response
        .content_length()
        .is_some_and(|length| length > reviewed.kind.max_bytes())
    {
        return Err(DownloadError::TooLarge {
            limit: reviewed.kind.max_bytes(),
        });
    }
    let total = response.content_length();
    persist_reader_observed(response, reviewed, quarantine_dir, total, progress)
}

#[cfg(test)]
fn persist_reader(
    reader: impl Read,
    reviewed: &ReviewedSource,
    quarantine_dir: &Path,
) -> Result<QuarantinedSource, DownloadError> {
    persist_reader_observed(reader, reviewed, quarantine_dir, None, &|_, _| {})
}

fn persist_reader_observed(
    mut reader: impl Read,
    reviewed: &ReviewedSource,
    quarantine_dir: &Path,
    total: Option<u64>,
    progress: &dyn Fn(u64, Option<u64>),
) -> Result<QuarantinedSource, DownloadError> {
    fs::create_dir_all(quarantine_dir)?;
    let mut temporary = NamedTempFile::new_in(quarantine_dir)?;
    let mut hasher = Sha256::new();
    let mut size = 0_u64;
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let read = reader.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        size = size
            .checked_add(read as u64)
            .ok_or(DownloadError::TooLarge {
                limit: reviewed.kind.max_bytes(),
            })?;
        if size > reviewed.kind.max_bytes() {
            return Err(DownloadError::TooLarge {
                limit: reviewed.kind.max_bytes(),
            });
        }
        hasher.update(&buffer[..read]);
        temporary.write_all(&buffer[..read])?;
        progress(size, total);
    }
    temporary.flush()?;
    temporary.as_file().sync_all()?;

    let sha256 = format!("{:x}", hasher.finalize());
    let path = quarantine_dir.join(format!("{sha256}.{}", reviewed.kind.extension()));
    let reused = match temporary.persist_noclobber(&path) {
        Ok(_) => false,
        Err(error) if error.error.kind() == io::ErrorKind::AlreadyExists => true,
        Err(error) => return Err(DownloadError::Io(error.error)),
    };
    Ok(QuarantinedSource {
        path,
        sha256,
        size,
        kind: reviewed.kind,
        reused,
    })
}

fn resolve_public_addresses(host: &str) -> Result<Vec<SocketAddr>, DownloadError> {
    if let Ok(ip) = host.parse::<IpAddr>() {
        if !is_public_ip(ip) {
            return Err(DownloadError::LocalDestination);
        }
        return Ok(vec![SocketAddr::new(ip, 443)]);
    }
    let addresses = (host, 443)
        .to_socket_addrs()
        .map_err(|error| DownloadError::Dns(error.to_string()))?
        .collect::<BTreeSet<_>>();
    if addresses.is_empty() {
        return Err(DownloadError::NoPublicAddress);
    }
    if addresses.iter().any(|address| !is_public_ip(address.ip())) {
        return Err(DownloadError::LocalDestination);
    }
    Ok(addresses.into_iter().collect())
}

fn unbracket_host(host: &str) -> &str {
    host.strip_prefix('[')
        .and_then(|value| value.strip_suffix(']'))
        .unwrap_or(host)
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
    use std::io::Cursor;

    #[test]
    fn recognizes_supported_direct_formats() {
        let cases = [
            ("https://mods.example/test.khmod", SourceKind::Khmod),
            ("https://mods.example/test.PAK", SourceKind::UnrealPak),
            (
                "https://mods.example/test.kh1pcpatch",
                SourceKind::Kh1PcPatch,
            ),
            (
                "https://mods.example/test.kh2pcpatch",
                SourceKind::Kh2PcPatch,
            ),
            (
                "https://mods.example/test.compcpatch",
                SourceKind::ComPcPatch,
            ),
            (
                "https://mods.example/test.bbspcpatch",
                SourceKind::BbsPcPatch,
            ),
            (
                "https://mods.example/test.dddpcpatch",
                SourceKind::DddPcPatch,
            ),
        ];
        for (url, expected) in cases {
            assert_eq!(review_source_url(url).expect("valid URL").kind, expected);
        }
    }

    #[test]
    fn rejects_local_insecure_credentialed_and_unknown_urls() {
        for url in [
            "http://mods.example/test.pak",
            "https://localhost/test.pak",
            "https://127.0.0.1/test.pak",
            "https://[::1]/test.pak",
            "https://user:pass@mods.example/test.pak",
            "https://mods.example:8443/test.pak",
            "https://mods.example/test.zip",
        ] {
            assert!(review_source_url(url).is_err(), "accepted {url}");
        }
    }

    #[test]
    fn content_is_named_by_hash_and_never_overwritten() {
        let directory = tempfile::tempdir().expect("temporary directory");
        let review = review_source_url("https://mods.example/test.pak").expect("valid URL");
        let first = persist_reader(Cursor::new(b"synthetic pak"), &review, directory.path())
            .expect("first quarantine write");
        let second = persist_reader(Cursor::new(b"synthetic pak"), &review, directory.path())
            .expect("reused quarantine write");

        assert_eq!(first.sha256, second.sha256);
        assert_eq!(first.size, 13);
        assert!(!first.reused);
        assert!(second.reused);
        assert_eq!(
            fs::read(first.path).expect("stored content"),
            b"synthetic pak"
        );
    }

    #[test]
    fn public_address_filter_blocks_reserved_ranges() {
        for ip in [
            "10.0.0.1",
            "100.64.0.1",
            "127.0.0.1",
            "169.254.1.1",
            "192.0.2.1",
            "198.51.100.1",
            "203.0.113.1",
            "::1",
            "fd00::1",
            "fe80::1",
            "2001:db8::1",
        ] {
            assert!(!is_public_ip(ip.parse().expect("valid IP")), "allowed {ip}");
        }
        assert!(is_public_ip("1.1.1.1".parse().expect("valid IP")));
        assert!(is_public_ip(
            "2606:4700:4700::1111".parse().expect("valid IP")
        ));
    }
}
