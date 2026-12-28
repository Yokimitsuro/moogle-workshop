//! Downloads a file from a URL.

use reqwest::Url;
use reqwest::blocking::Client;
use reqwest::redirect::Policy;
use std::net::IpAddr;
use std::path::Path;
use std::time::Duration;

use crate::address::{resolve_public_addresses, unbracket_host};
use crate::error::DownloadError;
use crate::quarantine::{QuarantinedSource, store};
use crate::review::review_source_url;

/// Downloads a file to `folder`. `progress` gets the bytes so far and the total, if the
/// server says it.
///
/// It does not follow redirects, and it connects to the same address that was checked.
pub fn download_with_progress(
    input: &str,
    folder: &Path,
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
    let response = builder
        .build()?
        .get(url)
        .header("Accept", "application/octet-stream")
        .header("User-Agent", "Moogle-Workshop/0.1")
        .send()?;
    if !response.status().is_success() {
        return Err(DownloadError::HttpStatus(response.status().as_u16()));
    }
    let total = response.content_length();
    let limit = reviewed.kind.max_bytes();
    if total.is_some_and(|total| total > limit) {
        return Err(DownloadError::TooLarge { limit });
    }
    store(response, &reviewed, folder, total, progress)
}
