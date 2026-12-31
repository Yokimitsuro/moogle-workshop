use moogle_library::PackageRecord;
use moogle_repository_import::RepositoryDependencyReview;
use serde::Serialize;

use crate::system::host::display_path;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ModSummary {
    id: String,
    version: String,
    name: String,
    authors: Vec<String>,
    path: String,
    variants: Vec<ModVariantSummary>,
    /// The profiles that have it just after importing it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) auto_profile_ids: Vec<String>,
    /// The player has to choose its profile.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) needs_profile: bool,
    /// The other mods that are missing. With any of them, this one was not added.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) needed: Vec<RepositoryDependencyReview>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ModVariantSummary {
    id: String,
    games: Vec<String>,
    editions: Vec<String>,
    operation_count: usize,
    options: Vec<ModOptionSummary>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ModOptionSummary {
    id: String,
    name: String,
    operation_count: usize,
    group: Option<String>,
}

pub(crate) fn mod_summary_from_record(record: &PackageRecord) -> ModSummary {
    ModSummary {
        auto_profile_ids: Vec::new(),
        needs_profile: false,
        needed: Vec::new(),
        id: record.key.mod_id.to_string(),
        version: record.key.version.to_string(),
        name: record.name.clone(),
        authors: record.authors.clone(),
        path: display_path(&record.path),
        variants: record
            .variants
            .iter()
            .map(|variant| ModVariantSummary {
                id: variant.id.clone(),
                games: variant.games.iter().map(ToString::to_string).collect(),
                editions: variant.editions.iter().map(ToString::to_string).collect(),
                operation_count: variant.operation_count,
                options: variant
                    .options
                    .iter()
                    .map(|option| ModOptionSummary {
                        id: option.id.clone(),
                        name: option.name.clone(),
                        operation_count: option.operation_count,
                        group: option.group.clone(),
                    })
                    .collect(),
            })
            .collect(),
    }
}
