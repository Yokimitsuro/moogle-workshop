use moogle_external_tools::khmelonmix as tool;
use serde::Deserialize;
use std::io::Read;
use std::time::Duration;

use super::Result;

const MAX_RELEASE_METADATA_BYTES: u64 = 256 * 1024;
const MAX_RELEASE_ARCHIVE_BYTES: usize = 512 * 1024 * 1024;
const RELEASE_API: &str = "https://api.github.com/repos/vitor251093/KHMelonMix/releases/latest";
const DOWNLOADS: &str = "https://github.com/vitor251093/KHMelonMix/releases/download";

pub(super) fn tool_version() -> String {
    tool::VERSION.into()
}

pub(super) fn pinned_executable_size() -> u64 {
    tool::this_system().program_size
}

pub(super) fn pinned_executable_sha256() -> String {
    tool::this_system().program_sha256.into()
}

#[derive(Debug, Clone)]
pub(super) struct ReleaseArtifact {
    pub(super) version: String,
    pub(super) url: String,
    pub(super) size: usize,
    pub(super) sha256: String,
    pub(super) release_url: String,
}

#[derive(Deserialize)]
pub(super) struct GithubRelease {
    pub(super) tag_name: String,
    pub(super) html_url: String,
    pub(super) assets: Vec<GithubAsset>,
}

#[derive(Deserialize)]
pub(super) struct GithubAsset {
    pub(super) name: String,
    pub(super) size: usize,
    pub(super) digest: Option<String>,
    pub(super) browser_download_url: String,
}

pub(super) fn pinned_release() -> ReleaseArtifact {
    let build = tool::this_system();
    ReleaseArtifact {
        version: tool::VERSION.into(),
        url: format!("{DOWNLOADS}/v{}/{}", tool::VERSION, build.archive_name),
        size: build.archive_size,
        sha256: build.archive_sha256.into(),
        release_url: tool::DESCRIPTOR.releases_url.into(),
    }
}

pub(super) fn latest_release() -> Result<ReleaseArtifact> {
    let client = reqwest::blocking::Client::builder()
        .user_agent("MoogleWorkshop/0.1")
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(20))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|error| error.to_string())?;
    let response = client
        .get(RELEASE_API)
        .header("Accept", "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2022-11-28")
        .send()
        .and_then(|response| response.error_for_status())
        .map_err(|error| format!("Could not check the latest KHMelonMix release: {error}"))?;
    if response
        .content_length()
        .is_some_and(|size| size > MAX_RELEASE_METADATA_BYTES)
    {
        return Err("KHMelonMix release metadata is too large".into());
    }
    let mut bytes = Vec::new();
    response
        .take(MAX_RELEASE_METADATA_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;
    if bytes.len() as u64 > MAX_RELEASE_METADATA_BYTES {
        return Err("KHMelonMix release metadata is too large".into());
    }
    let release: GithubRelease = serde_json::from_slice(&bytes)
        .map_err(|error| format!("Invalid KHMelonMix release metadata: {error}"))?;
    validate_release_metadata(release)
}

pub(super) fn validate_release_metadata(release: GithubRelease) -> Result<ReleaseArtifact> {
    let version_text = release
        .tag_name
        .strip_prefix('v')
        .unwrap_or(&release.tag_name);
    let version = semver::Version::parse(version_text)
        .map_err(|_| "The latest KHMelonMix release does not use semantic versioning")?;
    let archive_name = tool::this_system().archive_name;
    let asset = release
        .assets
        .into_iter()
        .find(|asset| asset.name == archive_name)
        .ok_or("The latest KHMelonMix release has no archive for this system")?;
    if asset.size == 0 || asset.size > MAX_RELEASE_ARCHIVE_BYTES {
        return Err("The latest KHMelonMix archive has an unsafe size".into());
    }
    let digest = asset
        .digest
        .ok_or("The latest KHMelonMix archive has no published SHA-256 digest")?;
    let sha256 = digest
        .strip_prefix("sha256:")
        .filter(|value| value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .ok_or("The latest KHMelonMix archive has an invalid SHA-256 digest")?
        .to_ascii_lowercase();
    let expected_url = format!("{DOWNLOADS}/v{version}/{archive_name}");
    if asset.browser_download_url != expected_url {
        return Err("The latest KHMelonMix archive URL is not approved".into());
    }
    let expected_page =
        format!("https://github.com/vitor251093/KHMelonMix/releases/tag/v{version}");
    if release.html_url != expected_page {
        return Err("The latest KHMelonMix release page is not approved".into());
    }
    Ok(ReleaseArtifact {
        version: version.to_string(),
        url: asset.browser_download_url,
        size: asset.size,
        sha256,
        release_url: tool::DESCRIPTOR.releases_url.into(),
    })
}
