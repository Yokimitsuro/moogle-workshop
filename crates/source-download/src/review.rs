//! Checks a URL before it is used.

use reqwest::Url;
use std::net::IpAddr;

use crate::address::{is_public_ip, unbracket_host};
use crate::error::DownloadError;
use crate::kind::SourceKind;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewedSource {
    pub normalized_url: String,
    pub kind: SourceKind,
}

/// Checks the URL of a file without connecting to it.
pub fn review_source_url(input: &str) -> Result<ReviewedSource, DownloadError> {
    let url = review_server(input)?;
    let kind = SourceKind::from_path(url.path()).ok_or(DownloadError::UnsupportedFormat)?;
    Ok(ReviewedSource {
        normalized_url: url.to_string(),
        kind,
    })
}

/// Checks that a URL is of a server on the internet, without connecting to it.
pub(crate) fn review_server(input: &str) -> Result<Url, DownloadError> {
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

    url.set_fragment(None);
    Ok(url)
}
