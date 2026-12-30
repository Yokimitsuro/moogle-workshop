//! The games of the HD collections.

use moogle_adapter_pc::{BuildEvent, Error, PcAdapter, extraction_size, has_changed_packages};
use moogle_domain::InstallationId;
use moogle_mod_creator::Progress;
use std::io::ErrorKind;
use std::path::Path;

use super::{Done, Game, HAS_MODS, NO_SPACE, Result, observer, prepare_folder};
use crate::imports::jobs::CANCELLED;

pub(super) fn extract(
    game: &Game<'_>,
    destination: &Path,
    with_remastered: bool,
    progress: Progress<'_>,
) -> Result<Done> {
    if has_changed_packages(game.root).map_err(|error| text_of(&error))? {
        return Err(HAS_MODS.into());
    }
    let id = InstallationId::new();
    let adapter = PcAdapter::open(game.id, game.root, "dt", id, &mut observer(progress))
        .map_err(|error| text_of(&error))?;
    let size = size_on_disk(game.id, with_remastered);
    let folder = prepare_folder(game.id, destination, size)?;
    // The player sees how much of that size is done.
    let observer = &mut |event: BuildEvent| {
        progress(
            event.phase,
            part_of(size, event.completed, event.total),
            size,
        )
    };
    let extracted = adapter
        .extract(&folder, with_remastered, observer)
        .map_err(|error| text_of(&error))?;
    Ok((folder, extracted))
}

fn size_on_disk(game: &str, with_remastered: bool) -> u64 {
    extraction_size(game).map_or(0, |size| {
        size.original + if with_remastered { size.remastered } else { 0 }
    })
}

fn part_of(size: u64, done: u64, total: u64) -> u64 {
    let part = u128::from(size) * u128::from(done.min(total)) / u128::from(total.max(1));
    u64::try_from(part).unwrap_or(size)
}

fn text_of(error: &Error) -> String {
    match error {
        Error::Cancelled => CANCELLED.into(),
        Error::Io(error) if error.kind() == ErrorKind::StorageFull => NO_SPACE.into(),
        error => error.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_progress_ends_with_the_whole_size() {
        assert_eq!(part_of(45_000, 0, 16), 0);
        assert_eq!(part_of(45_000, 4, 16), 11_250);
        assert_eq!(part_of(45_000, 16, 16), 45_000);
        assert_eq!(part_of(45_000, 0, 0), 0);
        assert_eq!(part_of(u64::MAX, 7, 7), u64::MAX);
        assert!(size_on_disk("kh2-final-mix", true) > size_on_disk("kh2-final-mix", false));
    }

    #[test]
    fn a_full_disk_and_a_cancellation_are_explained() {
        let full = std::io::Error::from(ErrorKind::StorageFull);
        assert_eq!(text_of(&Error::Io(full)), NO_SPACE);
        assert_eq!(text_of(&Error::Cancelled), CANCELLED);
    }
}
