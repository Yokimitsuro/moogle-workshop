//! On Linux the games run with the Proton that Steam uses for them, or with the Wine that
//! Heroic uses for the ones of Epic.

use moogle_domain::{Flatpak, GameCommand};
use moogle_process_memory::running_programs;
use moogle_store_epic::{DiscoveryLimits, HeroicError, discover_epic_auto, heroic_command};
use moogle_store_steam::{ProtonError, proton_command};
use std::path::Path;
use std::process::Command;

use crate::play::{Explain as _, Result};
use crate::system::host::current_host;

pub(super) const NAME: &str = "Proton";

/// The process of an application of Flatpak that is open.
fn open_application(flatpak: &Flatpak) -> Option<u32> {
    let mut command = Command::new("flatpak");
    crate::system::app_image::hide_from(&mut command);
    let answer = command.args(Flatpak::LIST).output().ok()?;
    flatpak.open_in(&String::from_utf8_lossy(&answer.stdout))
}

/// How a game starts, and whether it is from Steam. `cache` is another folder that it has to see.
pub(super) fn find(root: &Path, game: &Path, cache: &Path) -> Result<(GameCommand, bool)> {
    match proton_command(root, game, &[cache]) {
        Err(ProtonError::NotFromSteam) => Ok((in_heroic(root, game, cache)?, false)),
        from_steam => Ok((from_steam.explain()?, true)),
    }
}

/// The same, but only when it can start now.
pub(super) fn command(root: &Path, game: &Path, cache: &Path) -> Result<GameCommand> {
    let (mut command, is_from_steam) = find(root, game, cache)?;
    if !is_from_steam {
        return Ok(command);
    }
    let is_open = match &mut command.flatpak {
        Some(flatpak) => {
            flatpak.joins = open_application(flatpak);
            flatpak.joins.is_some()
        }
        None => running_programs()?.iter().any(|name| name == "steam"),
    };
    if !is_open {
        return Err("Open Steam before playing. The games need it on Linux.".into());
    }
    Ok(command)
}

fn in_heroic(root: &Path, game: &Path, cache: &Path) -> Result<GameCommand> {
    let installed = discover_epic_auto(current_host(), &[], &DiscoveryLimits::default());
    match heroic_command(&installed, root, game, &[cache]) {
        Err(HeroicError::NotFromHeroic) => {
            Err("Only the games of Steam and Heroic can be started on Linux".into())
        }
        command => command.explain(),
    }
}
