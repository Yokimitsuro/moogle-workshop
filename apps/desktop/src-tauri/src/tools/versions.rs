//! Which tools have a newer version.

use moogle_modding_tools::InstalledTool;
use reqwest::Url;
use reqwest::header::LOCATION;

use super::Result;
use crate::github::{client, unreachable};

/// The ones that do not answer are left out: they still work, and they are asked again later.
pub(super) fn outdated(tools: &[InstalledTool]) -> Vec<String> {
    std::thread::scope(|scope| {
        let asking: Vec<_> = tools
            .iter()
            .map(|tool| (tool, scope.spawn(|| latest(&tool.repository))))
            .collect();
        asking
            .into_iter()
            .filter_map(|(tool, answer)| Some((tool, answer.join().ok()?.ok()??)))
            .filter(|(tool, latest)| tool.version != *latest)
            .map(|(tool, _)| tool.repository.clone())
            .collect()
    })
}

/// The page of the last version sends to the one with its name. Asking for it does not use up
/// what GitHub allows without an account.
fn latest(repository: &str) -> Result<Option<String>> {
    let page = format!("https://github.com/{repository}/releases/latest");
    let answer = client()?.head(page).send().map_err(unreachable)?;
    let location = answer.headers().get(LOCATION);
    Ok(location
        .and_then(|location| location.to_str().ok())
        .and_then(version_in))
}

fn version_in(address: &str) -> Option<String> {
    let url = Url::parse(address).ok()?;
    let (_, version) = url.path().split_once("/releases/tag/")?;
    let version = percent_encoding::percent_decode_str(version).decode_utf8();
    version.ok().map(|version| version.into_owned())
}

#[cfg(test)]
mod tests {
    use super::version_in;

    #[test]
    fn the_address_of_a_release_has_its_version() {
        let version = |end: &str| version_in(&format!("https://github.com/Aqua/Editor/{end}"));
        assert_eq!(version("releases/tag/v1.2").as_deref(), Some("v1.2"));
        assert_eq!(
            version("releases/tag/editor%2Fv1%2B2").as_deref(),
            Some("editor/v1+2")
        );
        // Without releases, it goes to the list.
        assert_eq!(version("releases"), None);
        assert_eq!(version_in("/relative"), None);
    }
}
