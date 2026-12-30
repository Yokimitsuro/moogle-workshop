//! Kingdom Hearts III and 0.2.

use moogle_adapter_unreal_pak::{Error, GamePaks, Key, PakError};
use moogle_mod_creator::Progress;
use std::io::ErrorKind;
use std::path::Path;

use super::{Done, Game, NEEDS_KEY, NO_SPACE, Result, observer, prepare_folder};
use crate::imports::jobs::CANCELLED;

pub(super) fn extract(game: &Game<'_>, destination: &Path, progress: Progress<'_>) -> Result<Done> {
    let key = Key::parse(game.key.ok_or(NEEDS_KEY)?).map_err(|error| error.to_string())?;
    let paks = GamePaks::open(game.id, game.root, &key, &mut observer(progress))
        .map_err(|error| text_of(&error))?;
    let folder = prepare_folder(game.id, destination, paks.size())?;
    let extracted = paks
        .extract(&folder, &mut observer(progress))
        .map_err(|error| text_of(&error))?;
    Ok((folder, extracted))
}

fn text_of(error: &Error) -> String {
    match error {
        Error::Cancelled => CANCELLED.into(),
        Error::Io(error) if error.kind() == ErrorKind::StorageFull => NO_SPACE.into(),
        // The player only knows that the files cannot be read.
        Error::Pak(PakError::Damaged(_) | PakError::Unsupported(_)) => {
            "the files of the game cannot be read".into()
        }
        error => error.to_string(),
    }
}
