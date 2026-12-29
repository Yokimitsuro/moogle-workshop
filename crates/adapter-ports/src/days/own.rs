//! The mods that the player put in the folder of the game. Their files are never changed: a
//! profile only says which ones are on.
//!
//! How each one was before is written down, so the choice of a profile does not stay when
//! another one is played.

use moogle_product_catalog::{MAX_MOD_INI_BYTES, MOD_INI, ModIni, is_days_mod_folder};
use std::collections::BTreeMap;
use std::fs::File;
use std::io::Read as _;
use std::path::Path;

use super::DaysMods;
use super::order::{self, ORDER, States, Wanted};
use super::workspace::{WORKSPACE, Workspace};
use crate::error::Result;

/// Which mods a profile turns on or off. The ones that are not here stay as the player has them.
pub type Choices = BTreeMap<String, bool>;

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
    /// The mods of the player, in the order that the game gives them.
    pub fn own_mods(&self) -> Result<Vec<OwnMod>> {
        let listed = order::states(&order::read(&self.root.join(ORDER))?);
        let before = before(&self.root)?;
        let mods = own_names(&self.mods)?.into_iter().map(|folder| {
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

    /// Writes the order of our mods and which ones of the player are on.
    pub(super) fn set_order(
        &self,
        workspace: &Workspace,
        ours: &[&str],
        choices: &Choices,
    ) -> Result<()> {
        let listed = order::states(&order::read(&self.root.join(ORDER))?);
        let old = before(&self.root)?;
        let mut names = own_names(&self.mods)?;
        // A folder that is not there now can come back.
        let gone = old.keys().filter(|name| listed.contains_key(*name));
        let gone = gone.filter(|name| !names.contains(name)).cloned();
        names.extend(gone.collect::<Vec<_>>());

        let mut new = States::new();
        let own = names.into_iter().map(|name| {
            let is_on = as_the_player_has_it(&name, &listed, &old);
            let wanted = choices.get(&name).copied().unwrap_or(is_on);
            if wanted != is_on {
                new.insert(name.clone(), is_on);
            }
            (name, wanted)
        });
        let own = own.collect::<Vec<_>>();
        // If the application is closed halfway, nothing of the old list has been forgotten.
        let mut both = old.clone();
        both.extend(new.clone());
        write_before(workspace, &old, &both)?;
        order::update(&self.root, &Wanted { ours, own: &own })?;
        write_before(workspace, &both, &new)
    }

    /// Whether a profile changed which mods of the player are on.
    pub(super) fn has_choices(&self) -> Result<bool> {
        Ok(!before(&self.root)?.is_empty())
    }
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
