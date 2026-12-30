//! Melody of Memory.

use moogle_adapter_ports::{Error, MelodyFiles, Password, has_installed_mods};
use moogle_mod_creator::Progress;
use std::io::ErrorKind;
use std::path::Path;

use super::{Done, Game, HAS_MODS, NEEDS_KEY, NO_SPACE, Result, observer, prepare_folder};
use crate::imports::jobs::CANCELLED;

/// What the files take, more or less.
pub(super) const SIZE: u64 = 8_400_000_000;

pub(super) fn extract(game: &Game<'_>, destination: &Path, progress: Progress<'_>) -> Result<Done> {
    let password = game.key.ok_or(NEEDS_KEY)?;
    let password = Password::parse(password).map_err(|error| error.to_string())?;
    if has_installed_mods(game.root).map_err(|error| text_of(&error))? {
        return Err(HAS_MODS.into());
    }
    let files = MelodyFiles::open(game.root, Some(password)).map_err(|error| text_of(&error))?;
    let folder = prepare_folder(game.id, destination, SIZE)?;
    let extracted = files
        .extract(&folder, &mut observer(progress))
        .map_err(|error| text_of(&error))?;
    Ok((folder, extracted))
}

pub(in crate::creator) fn text_of(error: &Error) -> String {
    match error {
        Error::Cancelled => CANCELLED.into(),
        Error::Io(error) if error.kind() == ErrorKind::StorageFull => NO_SPACE.into(),
        error => error.to_string(),
    }
}
