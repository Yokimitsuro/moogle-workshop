//! What a profile needs to play: a copy of the ROM with its mods, and its own saved game.

use moogle_adapter_api::{ContentProvider, Observer};
use moogle_domain::PatchPlan;
use sha2::{Digest, Sha256};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use tempfile::NamedTempFile;

use crate::changes::{Changes, Layout, read_plan};
use crate::copy;
use crate::error::{Error, Result};
use crate::rom::Rom;

const ROM: &str = "nds";
const SAVED_GAME: &str = "sav";
/// Says which mods the copy has.
const RECORD: &str = "mods";
const UNFINISHED: &str = "part";
/// Free space that must be left in the disk.
const SPACE_MARGIN: u64 = 64 * 1024 * 1024;

/// Whether a file of the folder belongs to the player. The others can be made again.
#[must_use]
pub fn is_saved_game(path: &Path) -> bool {
    let extension = path.extension().and_then(|extension| extension.to_str());
    !matches!(extension, Some(ROM | RECORD | UNFINISHED))
}

/// The files of a profile. The emulator keeps the saved game with the name of the ROM.
#[derive(Debug, Clone)]
pub struct ModdedGame {
    folder: PathBuf,
    name: String,
}

impl ModdedGame {
    /// `name` must be different for each profile, and it has no extension.
    #[must_use]
    pub fn new(folder: PathBuf, name: String) -> Self {
        Self { folder, name }
    }

    fn file(&self, extension: &str) -> PathBuf {
        self.folder.join(format!("{}.{extension}", self.name))
    }

    /// Returns the ROM to play. It is only made again when the mods or the original change.
    pub fn prepare(
        &self,
        rom: &Rom,
        plan: &PatchPlan,
        content: &dyn ContentProvider,
        observer: &mut Observer<'_>,
    ) -> Result<PathBuf> {
        let changes = read_plan(rom, plan)?;
        let layout = Layout::new(rom, &changes)?;
        let key = key(rom, &changes);
        let target = self.file(ROM);
        if self.has(&key) {
            return Ok(target);
        }
        fs::create_dir_all(&self.folder)?;
        // The old copy goes first, because each one is as big as the game.
        self.remove_copy()?;
        let required = rom.size.max(layout.end.into()) + SPACE_MARGIN;
        let available = fs2::available_space(&self.folder)?;
        if required > available {
            return Err(Error::Space {
                required,
                available,
            });
        }
        let mut copy = self.temporary()?;
        copy::write(
            rom,
            &changes,
            &layout,
            content,
            copy.as_file_mut(),
            observer,
        )?;
        copy.persist(&target).map_err(|error| error.error)?;
        fs::write(self.file(RECORD), record(&key, &target)?)?;
        Ok(target)
    }

    /// Whether the copy has these mods and nobody changed it.
    fn has(&self, key: &str) -> bool {
        let expected = record(key, &self.file(ROM));
        let found = fs::read_to_string(self.file(RECORD));
        matches!((expected, found), (Ok(expected), Ok(found)) if expected == found)
    }

    /// Deletes the copy of the ROM. The saved game stays.
    pub fn remove_copy(&self) -> Result<()> {
        for extension in [RECORD, ROM, UNFINISHED] {
            match fs::remove_file(self.file(extension)) {
                Err(error) if error.kind() != ErrorKind::NotFound => return Err(error.into()),
                _ => {}
            }
        }
        Ok(())
    }

    /// Where the emulator keeps the saved game of this copy.
    #[must_use]
    pub fn saved_game(&self, saves: Option<&Path>) -> PathBuf {
        saved_game_of(&self.file(ROM), saves)
    }

    /// The first time, the profile goes on from the saved game of the player. Later it has its
    /// own.
    pub fn start_saved_game(&self, original: &Rom, saves: Option<&Path>) -> Result<()> {
        let source = saved_game_of(original.path(), saves);
        let target = self.saved_game(saves);
        if target.try_exists()? || !source.is_file() {
            return Ok(());
        }
        let folder = target.parent().unwrap_or(&self.folder);
        fs::create_dir_all(folder)?;
        let mut copy = NamedTempFile::new_in(folder)?;
        std::io::copy(&mut fs::File::open(source)?, copy.as_file_mut())?;
        copy.as_file().sync_all()?;
        copy.persist_noclobber(&target)
            .map_err(|error| error.error)?;
        Ok(())
    }

    fn temporary(&self) -> Result<NamedTempFile> {
        // Always with the same name, so one that was left behind is deleted the next time.
        let file = tempfile::Builder::new()
            .prefix(&self.name)
            .suffix(&format!(".{UNFINISHED}"))
            .rand_bytes(0)
            .tempfile_in(&self.folder)?;
        Ok(file)
    }
}

/// Where the emulator keeps the saved game of a ROM. `saves` is its folder for all of them, if it
/// does not put each one beside its ROM.
#[must_use]
pub fn saved_game_of(rom: &Path, saves: Option<&Path>) -> PathBuf {
    let beside = rom.with_extension(SAVED_GAME);
    match saves {
        Some(saves) => saves.join(beside.file_name().unwrap_or_default()),
        None => beside,
    }
}

/// It is different when the ROM or any file of the mods is.
fn key(rom: &Rom, changes: &Changes<'_>) -> String {
    let mut digest = Sha256::new();
    digest.update(b"ds-copy-v1");
    digest.update(rom.size.to_le_bytes());
    digest.update(nanoseconds(rom.modified).to_le_bytes());
    digest.update(rom.header);
    for (file, content) in changes {
        digest.update((*file as u64).to_le_bytes());
        digest.update(content.size.to_le_bytes());
        digest.update(content.digest.to_string());
    }
    format!("{:x}", digest.finalize())
}

/// The mods of the copy, with its size and its date.
fn record(key: &str, copy: &Path) -> Result<String> {
    let metadata = fs::metadata(copy)?;
    let date = nanoseconds(metadata.modified().ok());
    Ok(format!("{key} {} {date}", metadata.len()))
}

fn nanoseconds(time: Option<SystemTime>) -> u128 {
    let since = time.and_then(|time| time.duration_since(UNIX_EPOCH).ok());
    since.map_or(0, |since| since.as_nanos())
}
