//! Which tools have a newer version.

use moogle_modding_tools::InstalledTool;
use moogle_source_download::GitHub;

/// The ones that do not answer are left out: they still work, and they are asked again later.
pub(super) fn outdated(tools: &[InstalledTool]) -> Vec<String> {
    std::thread::scope(|scope| {
        let asking: Vec<_> = tools
            .iter()
            .map(|tool| (tool, scope.spawn(|| GitHub::last_version(&tool.repository))))
            .collect();
        asking
            .into_iter()
            .filter_map(|(tool, answer)| Some((tool, answer.join().ok()?.ok()??)))
            .filter(|(tool, latest)| tool.version != *latest)
            .map(|(tool, _)| tool.repository.clone())
            .collect()
    })
}
