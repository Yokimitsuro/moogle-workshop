//! Asks the Epic launcher, or Heroic, to start a game.

use std::path::Path;

use crate::heroic::is_plain;
use crate::report::EpicDiscoveryReport;

/// The address that starts the game installed in this folder. The launcher
/// checks the account of the player, so some games do not start without it.
#[must_use]
pub fn launch_address(report: &EpicDiscoveryReport, root: &Path) -> Option<String> {
    let root = root.canonicalize().ok()?;
    let mut installations = report.installations.iter();
    let game = installations.find(|game| game.root.canonicalize().is_ok_and(|it| it == root))?;
    if game.heroic.is_some() {
        let name = Some(&game.app_name).filter(|name| is_plain(name))?;
        return Some(format!("heroic://launch?appName={name}&runner=legendary"));
    }
    let names = [
        game.namespace_id.as_str(),
        game.item_id.as_str(),
        game.app_name.as_str(),
    ];
    // Anything else could change the meaning of the address.
    let app = names.join("%3A");
    names
        .iter()
        .all(|name| is_plain(name))
        .then(|| format!("com.epicgames.launcher://apps/{app}?action=launch&silent=true"))
}
