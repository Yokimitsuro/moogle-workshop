//! Asks the Epic launcher to start a game.

use std::path::Path;

use crate::report::EpicDiscoveryReport;

/// The address that starts the game installed in this folder. The launcher
/// checks the account of the player, so some games do not start without it.
#[must_use]
pub fn launch_address(report: &EpicDiscoveryReport, root: &Path) -> Option<String> {
    let root = root.canonicalize().ok()?;
    let mut installations = report.installations.iter();
    let game = installations.find(|game| game.root.canonicalize().is_ok_and(|it| it == root))?;
    let names = [
        game.product.epic_namespace_id?,
        &game.item_id,
        &game.app_name,
    ];
    // Anything else could change the meaning of the address.
    let is_plain = |name: &str| {
        let mut letters = name.bytes();
        letters.all(|letter| letter.is_ascii_alphanumeric() || b"-_.".contains(&letter))
    };
    let app = names.join("%3A");
    names
        .iter()
        .all(|name| is_plain(name))
        .then(|| format!("com.epicgames.launcher://apps/{app}?action=launch&silent=true"))
}
