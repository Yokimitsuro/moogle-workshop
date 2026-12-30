//! Accepts only HTTPS addresses of public servers.

use moogle_source_download::is_public_ip;
use std::collections::BTreeSet;
use std::net::ToSocketAddrs as _;
use url::Url;

use crate::error::ImportError;

pub(crate) fn review_repository_url(input: &str) -> Result<Url, ImportError> {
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
