//! Separates the files of a profile by mod.

use moogle_domain::{ContentRef, PatchPlan};
use moogle_product_catalog::{DAYS_MODS, DAYS_PORT, PortFile, is_days_mod_folder, port_file};
use std::collections::BTreeMap;

use super::record::RECORD;
use crate::error::{Error, Result};
use crate::files::{install_path, installed_file};

/// A mod, with its folder in the game.
#[derive(Debug)]
pub struct ModFolder {
    pub(super) id: String,
    pub(super) name: String,
    /// By their path inside the folder, with forward slashes.
    pub(crate) files: BTreeMap<String, ContentRef>,
}

impl ModFolder {
    /// The files that run on their own if the player lets the game load them.
    pub fn libraries(&self) -> impl Iterator<Item = (&str, &ContentRef)> {
        self.files
            .iter()
            .filter(|(path, _)| path.to_ascii_lowercase().ends_with(".dll"))
            .map(|(path, content)| (path.as_str(), content))
    }
}

/// The mods of a plan. The first one is the most important.
pub fn read_plan(plan: &PatchPlan) -> Result<Vec<ModFolder>> {
    let mut mods = Vec::<ModFolder>::new();
    let mut names = BTreeMap::new();
    for operation in plan.operations() {
        let (path, content) = installed_file(operation)?;
        let (folder, file) = split(path).ok_or_else(|| Error::Unsupported(path.to_owned()))?;
        let id = operation.source_mod.as_str();
        let position = match mods.iter().position(|one| one.name == folder) {
            Some(position) if mods[position].id != id => {
                return Err(Error::Invalid("two mods use the same folder"));
            }
            Some(position) => position,
            None => {
                mods.push(ModFolder {
                    id: id.to_owned(),
                    name: folder.to_owned(),
                    files: BTreeMap::new(),
                });
                mods.len() - 1
            }
        };
        // An option of a mod can change one of its own files.
        let (_, key) = install_path(path)?;
        if let Some(previous) = names.insert(key, file) {
            mods[position].files.remove(previous);
        }
        mods[position]
            .files
            .insert(file.to_owned(), content.clone());
    }
    // The last mod of a plan wins, but the game wants that one first.
    mods.reverse();
    Ok(mods)
}

fn split(path: &str) -> Option<(&str, &str)> {
    let (folder, file) = path
        .strip_prefix(DAYS_MODS)?
        .strip_prefix('/')?
        .split_once('/')?;
    let is_allowed = is_days_mod_folder(folder)
        && port_file(DAYS_PORT, file) == PortFile::Install
        && !file.eq_ignore_ascii_case(RECORD);
    is_allowed.then_some((folder, file))
}
