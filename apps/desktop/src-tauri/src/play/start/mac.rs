//! On a Mac the games run with CrossOver, or with the Wine that Heroic uses for the ones of Epic.

use moogle_crossover::Bottle;
use moogle_domain::GameCommand;
use moogle_process_memory::running_programs;
use moogle_store_epic::{
    HeroicError, discover_epic, discover_epic_auto, epic_list, heroic_command,
};
use moogle_store_steam::{discover_steam, ensure_installation_idle, steam_folders};
use std::ffi::OsString;
use std::path::Path;

use crate::play::{Explain as _, Result};
use crate::system::host::current_host;

pub(super) const NAME: &str = "Wine";
const STEAM: &str = "steam.exe";

/// How a game starts, and whether it can be from Steam.
pub(super) fn find(root: &Path, game: &Path, _: &Path) -> Result<(GameCommand, bool)> {
    let installed = discover_epic_auto(current_host(), &[], &Default::default());
    match heroic_command(&installed, root, game, &[]) {
        Err(HeroicError::NotFromHeroic) => {}
        command => return Ok((command.explain()?, false)),
    }
    Ok((in_bottle(root, vec![game.into()])?, true))
}

/// The same, but only when it can start now.
pub(super) fn command(root: &Path, game: &Path, cache: &Path) -> Result<GameCommand> {
    let (command, is_in_bottle) = find(root, game, cache)?;
    if !is_in_bottle {
        return Ok(command);
    }
    let is_open = |name: &String| name.eq_ignore_ascii_case(STEAM);
    if ensure_installation_idle(root)?.is_some() && !running_programs()?.iter().any(is_open) {
        return Err("Open the Steam of CrossOver before playing. The games need it.".into());
    }
    Ok(command)
}

/// Runs something in the bottle of a game.
pub(super) fn in_bottle(root: &Path, arguments: Vec<OsString>) -> Result<GameCommand> {
    let bottle =
        bottle_of(root).ok_or("Only the games of CrossOver and Heroic can be started on a Mac")?;
    let command = bottle.command(arguments);
    command.ok_or_else(|| "CrossOver is missing from the applications".into())
}

/// The bottle that has the game. A game in another disk belongs to the one that has it in the
/// list of Steam or Epic, or to the only one.
fn bottle_of(root: &Path) -> Option<Bottle> {
    if let Some(bottle) = Bottle::around(root) {
        return Some(bottle);
    }
    let mut bottles = Bottle::all(&current_host());
    match bottles.iter().position(|bottle| has_game(bottle, root)) {
        Some(index) => Some(bottles.swap_remove(index)),
        None => bottles.pop().filter(|_| bottles.is_empty()),
    }
}

fn has_game(bottle: &Bottle, root: &Path) -> bool {
    let same = |other: &Path| match (root.canonicalize(), other.canonicalize()) {
        (Ok(root), Ok(other)) => root == other,
        _ => false,
    };
    let steam = discover_steam(current_host(), &steam_folders(bottle), &Default::default());
    let epic = discover_epic(
        current_host(),
        &[epic_list(bottle)],
        &[],
        &Default::default(),
    );
    steam.installations.iter().any(|one| same(&one.root))
        || epic.installations.iter().any(|one| same(&one.root))
}
