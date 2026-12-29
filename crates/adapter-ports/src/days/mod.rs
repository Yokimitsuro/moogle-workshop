//! Mods of 358/2 Days: a folder for each one, in the `mods` folder of the game.
//!
//! The folders of the profiles that are not in use wait next to `mods`, so changing the profile
//! only moves folders. The folders of the player are never touched, only turned on or off.

mod folder;
mod order;
mod own;
mod plan;
mod record;
mod switch;
mod workspace;

use moogle_adapter_api::{ContentProvider, Observer};
use moogle_product_catalog::DAYS_MODS;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use tempfile::TempDir;

use self::folder::{State, build, discardable, inspect, our_folders};
pub(crate) use self::order::ORDER;
use self::order::Wanted;
pub use self::own::{Choices, OwnMod};
pub use self::plan::{ModFolder, read_plan};
use self::record::Record;
use self::switch::Moves;
pub(crate) use self::workspace::WORKSPACE;
use self::workspace::Workspace;
use crate::error::{Error, Result};
use crate::files::{check_space, has_folder};

/// The mods that this application has in a game.
pub struct DaysMods {
    root: PathBuf,
    mods: PathBuf,
}

/// The mods of a profile, ready to go to the `mods` folder.
pub struct PreparedMods {
    mods: Vec<ModFolder>,
    /// The new folders. Missing ones are already in the game or waiting next to it.
    built: BTreeMap<String, PathBuf>,
    _temporary: Option<TempDir>,
    workspace: Workspace,
}

impl DaysMods {
    pub fn at(root: &Path) -> Result<Self> {
        let root = root.canonicalize()?;
        let mods = root.join(DAYS_MODS);
        has_folder(&mods)?;
        Ok(Self { root, mods })
    }

    /// What this application changed, from the folder of the game. Also the mods that wait.
    pub fn installed(&self) -> Result<Vec<String>> {
        let named = |folder: &'static str, path: &Path| -> Result<Vec<String>> {
            let names = our_folders(path)?.into_iter();
            Ok(names.map(|name| format!("{folder}/{name}")).collect())
        };
        let mut found = named(DAYS_MODS, &self.mods)?;
        found.extend(named(WORKSPACE, &self.root.join(WORKSPACE))?);
        if self.has_choices()? {
            found.push(ORDER.to_owned());
        }
        Ok(found)
    }

    /// Prepares the mods that the game does not have yet. The game does not change.
    pub fn prepare(
        &self,
        mods: Vec<ModFolder>,
        content: &dyn ContentProvider,
        observer: &mut Observer<'_>,
    ) -> Result<PreparedMods> {
        let workspace = Workspace::open(&self.root)?;
        let mut missing = Vec::new();
        for one in &mods {
            let in_game = self.mods.join(&one.name);
            let state = match inspect(&in_game, Some(one), observer)? {
                State::Missing => inspect(&workspace.path.join(&one.name), Some(one), observer)?,
                state => state,
            };
            if state != State::Ready {
                missing.push(one);
            }
        }
        let mut built = BTreeMap::new();
        let mut temporary = None;
        if !missing.is_empty() {
            let sizes = missing.iter().flat_map(|one| one.files.values());
            let size = sizes.map(|content| content.size).sum();
            if let Err(Error::Space { .. }) = check_space(&workspace.path, size) {
                // The mods that wait only save time. They can be made again.
                forget_waiting(&workspace, |id| !mods.iter().any(|one| one.id == id))?;
                check_space(&workspace.path, size)?;
            }
            let folder = workspace.temporary()?;
            build(folder.path(), &missing, content, observer)?;
            for one in missing {
                built.insert(one.name.clone(), folder.path().join(&one.name));
            }
            temporary = Some(folder);
        }
        Ok(PreparedMods {
            mods,
            built,
            _temporary: temporary,
            workspace,
        })
    }

    /// Leaves in the game only the mods of a profile. If something fails, it goes back.
    ///
    /// `choices` turns the mods of the player on or off. `is_in_library` says which of ours are
    /// still in use. The folders of the others are deleted.
    pub fn install(
        &self,
        prepared: &PreparedMods,
        choices: &Choices,
        is_in_library: &dyn Fn(&str) -> bool,
    ) -> Result<()> {
        let workspace = &prepared.workspace;
        let replaced = workspace.temporary()?;
        let mut moves = Moves::new(replaced.path());
        let result = self
            .switch(prepared, &mut moves)
            .and_then(|()| self.set_order(workspace, &names(&prepared.mods), choices));
        if let Err(error) = result {
            moves.undo();
            return Err(error);
        }
        // The game is ready. What cannot be deleted now is deleted another time.
        // Also the folders that a mod had with an older name.
        let is_active = |id: &str| prepared.mods.iter().any(|one| one.id == id);
        let _ = forget_waiting(workspace, |id| !is_in_library(id) || is_active(id));
        Ok(())
    }

    fn switch(&self, prepared: &PreparedMods, moves: &mut Moves) -> Result<()> {
        std::fs::create_dir_all(&self.mods)?;
        for name in our_folders(&self.mods)? {
            let in_game = self.mods.join(&name);
            if prepared.built.contains_key(&name) {
                moves.discard(&in_game)?;
            } else if !prepared.mods.iter().any(|one| one.name == name) {
                let place = prepared.free_place(&name, moves)?;
                moves.go(&in_game, &place)?;
            }
        }
        for one in &prepared.mods {
            let in_game = self.mods.join(&one.name);
            if let Some(new) = prepared.built.get(&one.name) {
                prepared.free_place(&one.name, moves)?;
                moves.go(new, &in_game)?;
            } else if !has_folder(&in_game)? {
                moves.go(&prepared.workspace.path.join(&one.name), &in_game)?;
            }
        }
        Ok(())
    }

    /// Leaves the game without our mods. They wait next to it for the next time.
    pub fn set_aside(&self, choices: &Choices) -> Result<()> {
        if self.installed()?.is_empty() && choices.is_empty() {
            return self.forget_order();
        }
        let prepared = PreparedMods {
            mods: Vec::new(),
            built: BTreeMap::new(),
            _temporary: None,
            workspace: Workspace::open(&self.root)?,
        };
        self.install(&prepared, choices, &|_| true)
    }

    /// Takes our mods out of the list of the game.
    fn forget_order(&self) -> Result<()> {
        let nothing = Wanted {
            ours: &[],
            own: &[],
        };
        order::update(&self.root, &nothing)
    }

    /// Deletes everything that this application has in the game.
    pub fn remove(&self, observer: &mut Observer<'_>) -> Result<()> {
        let mut installed = self.installed()?;
        installed.retain(|path| path != ORDER);
        for folder in &installed {
            // Fails before the first change if the player has work in one of them.
            inspect(&self.root.join(folder), None, observer)?;
        }
        if self.root.join(WORKSPACE).try_exists()? || !installed.is_empty() {
            let workspace = Workspace::open(&self.root)?;
            let deleted = workspace.temporary()?;
            let mut moves = Moves::new(deleted.path());
            for folder in &installed {
                if let Err(error) = moves.discard(&self.root.join(folder)) {
                    moves.undo();
                    return Err(error);
                }
            }
            deleted.close()?;
            self.set_order(&workspace, &[], &Choices::new())?;
            workspace.delete()?;
        }
        self.forget_order()
    }
}

impl PreparedMods {
    /// Where a mod waits. If there is an older folder, it is deleted.
    fn free_place(&self, name: &str, moves: &mut Moves) -> Result<PathBuf> {
        let place = self.workspace.path.join(name);
        inspect(&place, None, &mut |_| true)?;
        moves.discard(&place)?;
        Ok(place)
    }
}

/// Deletes the folders of some mods that wait, if they have nothing of the player.
fn forget_waiting(workspace: &Workspace, is_unused: impl Fn(&str) -> bool) -> Result<()> {
    let deleted = workspace.temporary()?;
    let mut moves = Moves::new(deleted.path());
    for name in our_folders(&workspace.path)? {
        let folder = workspace.path.join(name);
        let is_used = Record::read(&folder).is_some_and(|record| !is_unused(&record.id));
        if !is_used && discardable(&folder)? {
            moves.discard(&folder)?;
        }
    }
    Ok(())
}

fn names(mods: &[ModFolder]) -> Vec<&str> {
    mods.iter().map(|one| one.name.as_str()).collect()
}
