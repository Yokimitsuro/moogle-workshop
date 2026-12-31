//! Puts the PAK files and the videos of a profile in a game.

use fs2::available_space;
use moogle_adapter_api::{ContentProvider, GameNames, Observer};
use moogle_domain::{ContentRef, Digest, InstallPath, InstallationId, PatchPlan};
use moogle_installation_pc::validate_game_executable;
use moogle_transaction::{StagedBuild, StagedChange};
use std::fs::{self, File};
use std::io::ErrorKind;
use std::path::{MAIN_SEPARATOR_STR, Path, PathBuf};

use crate::error::{Error, Result};
use crate::io::{check, check_folders, copy_file, hash};
use crate::prepared::{Executable, PreparedUnrealPakBuild};
use crate::{games, plan};

/// Free space that must be left in the temporary folder.
const STAGING_MARGIN: u64 = 16 * 1024 * 1024;

pub struct UnrealPakAdapter {
    game: &'static str,
    root: PathBuf,
    id: InstallationId,
    executable: Executable,
    paks: InstallPath,
    fingerprint: String,
}

impl UnrealPakAdapter {
    /// Checks the folder of a game. It does not write anything.
    pub fn open(
        game: &str,
        root: &Path,
        id: InstallationId,
        observer: &mut Observer<'_>,
    ) -> Result<Self> {
        let game = games::find(game).ok_or_else(|| Error::Unsupported(game.to_owned()))?;
        let executable =
            validate_game_executable(game.product, game.id, root).map_err(Error::Executable)?;
        let root = root.canonicalize()?;
        if !executable.starts_with(&root) {
            return Err(Error::Invalid("executable escaped the installation root"));
        }
        let paks = InstallPath::new(game.paks.replace('/', MAIN_SEPARATOR_STR))
            .map_err(|_| Error::Invalid("built-in PAK path"))?;
        check_folders(&root, paks.as_path())?;
        let mods = root.join(paks.as_path()).join("~mods");
        if mods.try_exists()? {
            let metadata = fs::symlink_metadata(&mods)?;
            if metadata.file_type().is_symlink() || !metadata.is_dir() {
                return Err(Error::Invalid("~mods is not a regular directory"));
            }
        }
        let digest = hash(&executable, "checking-executable", observer)?;
        Ok(Self {
            game: game.id,
            root,
            id,
            executable: Executable {
                path: executable,
                digest,
            },
            paks,
            fingerprint: format!("unreal-pak:{}:{digest}", game.id),
        })
    }

    #[must_use]
    pub fn fingerprint(&self) -> &str {
        &self.fingerprint
    }

    #[must_use]
    pub const fn executable_digest(&self) -> Digest {
        self.executable.digest
    }

    pub fn validate_plan(&self, plan: &PatchPlan, observer: &mut Observer<'_>) -> Result<()> {
        let files = plan::files(self.game, plan, self.id)?;
        let total = (files.paks.len() + files.movies.len()) as u64;
        for done in 1..=total {
            check(observer, "validating-paks", done, total)?;
        }
        self.check_game(observer)
    }

    /// Copies the files of the mods to a temporary folder inside `parent`.
    pub fn prepare(
        &self,
        plan: &PatchPlan,
        content: &dyn ContentProvider,
        parent: &Path,
        observer: &mut Observer<'_>,
    ) -> Result<PreparedUnrealPakBuild> {
        let files = plan::files(self.game, plan, self.id)?;
        self.check_game(observer)?;
        let parent = parent.canonicalize()?;
        if parent.starts_with(&self.root) || self.root.starts_with(&parent) {
            return Err(Error::Invalid("staging must be outside the installation"));
        }
        let new = self.changes(&files, observer)?;
        check_space(&parent, &new)?;
        let temporary = tempfile::Builder::new()
            .prefix(&format!("moogle-{}-pak-stage-", self.game))
            .tempdir_in(parent)?;
        let mut changes = Vec::with_capacity(new.len());
        let total = new.len() as u64;
        for (index, change) in new.into_iter().enumerate() {
            check(observer, "staging-paks", index as u64, total)?;
            let name = format!("{index:04}.bin");
            let mut output = File::create_new(temporary.path().join(&name))?;
            copy_file(content, change.content, &mut output, observer)?;
            output.sync_all()?;
            changes.push(StagedChange {
                destination: change.destination,
                staged_path: InstallPath::new(name)
                    .map_err(|_| Error::Invalid("staged PAK path"))?,
                new_digest: change.content.digest,
                original_digest: change.original,
            });
        }
        check(observer, "staging-paks", total, total)?;
        let build = StagedBuild {
            plan_id: plan.id(),
            staging_root: temporary.path().to_owned(),
            changes,
        };
        let prepared = PreparedUnrealPakBuild {
            _temporary: temporary,
            root: self.root.clone(),
            plan: plan.clone(),
            build,
            executable: self.executable.clone(),
        };
        prepared.validate(prepared.build(), observer)?;
        Ok(prepared)
    }

    /// The place of each file. The videos that the game already has are left out.
    fn changes<'a>(
        &self,
        files: &plan::Files<'a>,
        observer: &mut Observer<'_>,
    ) -> Result<Vec<Change<'a>>> {
        let mut changes = Vec::new();
        for (index, pak) in files.paks.iter().enumerate() {
            let destination = self.destination(index, pak)?;
            if self.root.join(destination.as_path()).try_exists()? {
                return Err(Error::Invalid(
                    "managed PAK destination already exists outside the active snapshot",
                ));
            }
            changes.push(Change {
                destination,
                content: pak,
                original: None,
            });
        }
        let mut names = GameNames::new(&self.root);
        for (path, content) in &files.movies {
            let destination = names.find(path)?;
            let original = self.movie(&destination, observer)?;
            if original != Some(content.digest) {
                changes.push(Change {
                    destination,
                    content,
                    original,
                });
            }
        }
        Ok(changes)
    }

    /// The digest of a video of the game, if it has it.
    fn movie(&self, path: &InstallPath, observer: &mut Observer<'_>) -> Result<Option<Digest>> {
        let path = self.root.join(path.as_path());
        match fs::symlink_metadata(&path) {
            Ok(metadata) if metadata.is_file() => hash(&path, "checking", observer).map(Some),
            Ok(_) => Err(Error::Invalid("a video of the game is not a regular file")),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error.into()),
        }
    }

    /// The name starts with the position, because Unreal loads the files in that order.
    fn destination(&self, index: usize, content: &ContentRef) -> Result<InstallPath> {
        let id = content
            .package
            .as_str()
            .chars()
            .filter(|letter| letter.is_ascii_alphanumeric() || matches!(letter, '-' | '_'))
            .take(48)
            .collect::<String>();
        let digest = &content.digest.to_hex()[..16];
        let file = format!("Moogle_{index:06}_{id}_{digest}_P.pak");
        InstallPath::new(self.paks.as_path().join("~mods").join(file))
            .map_err(|_| Error::Invalid("managed PAK destination"))
    }

    fn check_game(&self, observer: &mut Observer<'_>) -> Result<()> {
        check_folders(&self.root, self.paks.as_path())?;
        self.executable.check(observer)
    }
}

/// A file of the profile, and the one that the game has in that place.
struct Change<'a> {
    destination: InstallPath,
    content: &'a ContentRef,
    original: Option<Digest>,
}

fn check_space(folder: &Path, changes: &[Change<'_>]) -> Result<()> {
    let required = changes.iter().try_fold(STAGING_MARGIN, |total, change| {
        total
            .checked_add(change.content.size)
            .ok_or(Error::Invalid("staging size"))
    })?;
    let available = available_space(folder)?;
    if required > available {
        return Err(Error::Space {
            required,
            available,
        });
    }
    Ok(())
}
