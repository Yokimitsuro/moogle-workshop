//! The parts of a mod that the player can leave out.

use serde::{Deserialize, Serialize};

use crate::manifest::{AssetOption, LegacyManifest, download_option};
use crate::release::ReleaseDownload;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RepositoryOption {
    pub id: String,
    pub name: String,
    /// What it adds to the download, in bytes.
    pub size: u64,
    /// Only one of the options with the same group can be on.
    #[serde(default)]
    pub group: Option<String>,
    /// The player already has it on.
    pub is_on: bool,
}

/// First the ones that have to be downloaded.
pub(crate) fn options_of(
    manifest: &LegacyManifest,
    release: Option<&ReleaseDownload>,
) -> Vec<RepositoryOption> {
    let mut options = Vec::<RepositoryOption>::new();
    for (name, size) in release.into_iter().flat_map(ReleaseDownload::parts) {
        let id = download_option(name);
        match options.iter_mut().find(|option| option.id == id) {
            Some(option) => option.size += size,
            None => {
                let (name, group) = (name.to_owned(), manifest.group_of(name).map(str::to_owned));
                options.push(new(AssetOption { id, name, group }, size));
            }
        }
    }
    let preferences = manifest.preference_options().into_iter();
    options.extend(preferences.map(|option| new(option, 0)));
    options
}

fn new(option: AssetOption, size: u64) -> RepositoryOption {
    RepositoryOption {
        id: option.id,
        name: option.name,
        size,
        group: option.group,
        is_on: false,
    }
}
