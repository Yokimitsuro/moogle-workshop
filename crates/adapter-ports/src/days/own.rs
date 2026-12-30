//! The mods that the player put in the folder of the game. Their files are never changed: a
//! profile only says which ones are on and in which order.
//!
//! How everything was before is written down, so the choice of a profile does not stay when
//! another one is played.

use moogle_product_catalog::{MAX_MOD_INI_BYTES, MOD_INI, ModIni, is_days_mod_folder};
use std::collections::BTreeMap;
use std::fs::File;
use std::io::Read as _;
use std::path::Path;

use super::order::{self, ORDER, States, Wanted};
use super::player_order::PlayerOrder;
use super::workspace::{WORKSPACE, Workspace};
use super::{DaysMods, ModFolder};
use crate::error::Result;

/// What a profile wants of the mods of the player.
#[derive(Debug, Clone, Default)]
pub struct Choices {
    /// Which ones are on or off. The others stay as the player has them.
    pub enabled: BTreeMap<String, bool>,
    /// The list of the profile, from the top. The mods that are not here go last.
    pub order: Vec<Listed>,
}

/// A mod in the list of a profile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Listed {
    /// One of the profile, by its identity.
    Profile(String),
    /// One of the player, by the name of its folder.
    Player(String),
}

impl Choices {
    pub(super) fn is_empty(&self) -> bool {
        let is_ours = |one: &Listed| matches!(one, Listed::Profile(_));
        self.enabled.is_empty() && self.order.iter().all(is_ours)
    }
}

const BEFORE: &str = "before.ini";
const PROJECT: &str = ".days";
const IGNORED: &str = ".ignore";

/// A mod that the player put in the game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnMod {
    /// The name of its folder, or of its `.days` file.
    pub folder: String,
    pub name: String,
    pub author: Option<String>,
    pub description: Option<String>,
    /// Whether the player has it on, without the choices of a profile.
    pub enabled: bool,
}

impl DaysMods {
    /// The mods of the player, in the order that they have without a profile.
    pub fn own_mods(&self) -> Result<Vec<OwnMod>> {
        let list = order::read(&self.root.join(ORDER))?;
        let listed = order::states(&list);
        let before = before(&self.root)?;
        let present = own_names(&self.mods)?;
        let names = PlayerOrder::read(&self.root)?.names(&order::names(&list), &present);
        let names = names.into_iter().filter(|name| present.contains(name));
        let mods = names.map(|folder| {
            let about = about(&self.mods.join(&folder));
            let stem = folder.strip_suffix(PROJECT).unwrap_or(&folder);
            OwnMod {
                enabled: as_the_player_has_it(&folder, &listed, &before),
                name: about.name.unwrap_or_else(|| stem.to_owned()),
                author: about.author,
                description: about.description,
                folder,
            }
        });
        Ok(mods.collect())
    }

    /// Writes the order of all the mods, and which ones of the player are on.
    pub(super) fn set_order(
        &self,
        workspace: &Workspace,
        ours: &[ModFolder],
        choices: &Choices,
    ) -> Result<()> {
        let list = order::read(&self.root.join(ORDER))?;
        let listed = order::states(&list);
        let present = own_names(&self.mods)?;
        let old_order = PlayerOrder::read(&self.root)?;
        // Also the ones that are not in the folder now, because they can come back.
        let player = old_order.names(&order::names(&list), &present);
        let names = mixed(ours, &player, &choices.order);
        let is_player = |name: &&String| player.contains(name);
        let wanted_order = names.iter().filter(is_player).cloned().collect::<Vec<_>>();
        let new_order = if wanted_order == player {
            PlayerOrder::default()
        } else {
            PlayerOrder::new(player.clone(), vec![wanted_order])
        };

        let old = before(&self.root)?;
        let mut new = States::new();
        let mods = names.into_iter().map(|name| {
            if !player.contains(&name) {
                return (name, true);
            }
            let is_on = as_the_player_has_it(&name, &listed, &old);
            let wanted = choices.enabled.get(&name).copied().unwrap_or(is_on);
            if wanted != is_on {
                new.insert(name.clone(), is_on);
            }
            (name, wanted)
        });
        let mods = mods.collect();
        // If the application is closed halfway, nothing of the old list has been forgotten.
        let mut both = old.clone();
        both.extend(new.clone());
        let both_orders = old_order.or(&player, &new_order);
        write_before(workspace, &old, &both)?;
        both_orders.save(workspace, &old_order)?;
        order::update(&self.root, &Wanted { mods, present })?;
        write_before(workspace, &both, &new)?;
        new_order.save(workspace, &both_orders)
    }

    /// Whether a profile changed something of the mods of the player.
    pub(super) fn has_choices(&self) -> Result<bool> {
        Ok(!before(&self.root)?.is_empty() || !PlayerOrder::read(&self.root)?.is_empty())
    }
}

/// All the names from the top. The dependencies decide the order of our mods, so each mod of
/// the player goes after the last one that the profile has above it.
fn mixed(ours: &[ModFolder], player: &[String], order: &[Listed]) -> Vec<String> {
    let mut above = 0;
    let mut places = Vec::<(usize, &String)>::new();
    for one in order {
        match one {
            Listed::Profile(id) => {
                let index = ours.iter().position(|one| one.id == *id);
                above = index.map_or(above, |index| above.max(index + 1));
            }
            Listed::Player(folder) if player.contains(folder) => places.push((above, folder)),
            Listed::Player(_) => {}
        }
    }
    let is_placed = |name: &String| order.contains(&Listed::Player(name.clone()));
    let others = player.iter().filter(|name| !is_placed(name));
    places.extend(others.map(|name| (ours.len(), name)));

    let mut names = Vec::with_capacity(ours.len() + player.len());
    for index in 0..=ours.len() {
        let here = places.iter().filter(|(place, _)| *place == index);
        names.extend(here.map(|(_, name)| (*name).clone()));
        names.extend(ours.get(index).map(|one| one.name.clone()));
    }
    names
}

/// If the list does not say what we wrote, the player changed it later, and that counts.
fn as_the_player_has_it(name: &str, listed: &States, before: &States) -> bool {
    let is_on = listed.get(name).copied().unwrap_or(true);
    match before.get(name) {
        Some(before) if is_on != *before => *before,
        _ => is_on,
    }
}

fn before(root: &Path) -> Result<States> {
    let path = root.join(WORKSPACE).join(BEFORE);
    Ok(order::states(&order::read(&path)?))
}

fn write_before(workspace: &Workspace, old: &States, new: &States) -> Result<()> {
    let path = workspace.path.join(BEFORE);
    if new.is_empty() && !old.is_empty() {
        return Ok(std::fs::remove_file(path)?);
    }
    let text = |states: &States| -> String {
        let lines = states.iter().map(|(name, is_on)| order::line(name, *is_on));
        lines.collect()
    };
    order::save(&path, text(old).as_bytes(), text(new).as_bytes())
}

/// First the folders and then the `.days` files, both by name, like the game.
fn own_names(mods: &Path) -> Result<Vec<String>> {
    let (mut folders, mut projects) = (Vec::new(), Vec::new());
    let entries = match std::fs::read_dir(mods) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error.into()),
    };
    for entry in entries {
        let path = entry?.path();
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        if name.starts_with('.') || is_days_mod_folder(name) {
            continue;
        }
        if path.is_dir() {
            // The player turned it off by hand, whatever the list says.
            if !path.join(IGNORED).is_file() {
                folders.push(name.to_owned());
            }
        } else if name.to_ascii_lowercase().ends_with(PROJECT) {
            projects.push(name.to_owned());
        }
    }
    folders.sort_unstable();
    projects.sort_unstable();
    folders.append(&mut projects);
    Ok(folders)
}

/// Many mods only have files, without anything written about them.
fn about(folder: &Path) -> ModIni {
    let mut bytes = Vec::new();
    let read = File::open(folder.join(MOD_INI))
        .and_then(|file| file.take(MAX_MOD_INI_BYTES).read_to_end(&mut bytes));
    read.map(|_| ModIni::read(&bytes)).unwrap_or_default()
}
