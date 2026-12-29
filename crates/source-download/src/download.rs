//! Downloads a file from a URL.

use reqwest::Url;
use reqwest::redirect::Policy;
use std::path::Path;
use std::time::Duration;

use crate::client::{USER_AGENT, client_of};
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
    let response = client_of(&url, Policy::none(), Duration::from_secs(2 * 60 * 60))?
        .get(url)
        .header("Accept", "application/octet-stream")
        .header("User-Agent", USER_AGENT)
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
