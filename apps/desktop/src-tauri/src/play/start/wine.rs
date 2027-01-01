//! Outside Windows the games run in a version of Wine. `runner` knows which one.

use moogle_adapter_pc::lua_backend::WINE_OVERRIDES;
use moogle_domain::GameCommand;
use std::collections::BTreeSet;
use std::fs::File;
use std::os::unix::process::CommandExt as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;
use tauri::Manager as _;

use super::runner;
use crate::play::saves::Session;
use crate::play::{Explain as _, Result};

/// What Wine says of the last game, to find out why one does not start.
const LOG: &str = "last-game.log";
/// Wine ends at once when it cannot start.
const FIRST_LOOK: Duration = Duration::from_secs(2);

/// The folders where the games may keep their saves. Each installation can have another Windows.
pub(crate) fn documents_of(_: &tauri::AppHandle, roots: &[PathBuf]) -> Vec<PathBuf> {
    // One that never started does not have saves.
    let commands = roots
        .iter()
        .filter_map(|root| runner::find(root, root, root).ok());
    let disks: BTreeSet<_> = commands.filter_map(|(command, _)| disk(&command)).collect();
    disks.iter().flat_map(|disk| documents(disk)).collect()
}

/// A game that is ready to start.
pub(in crate::play) struct Game {
    executable: PathBuf,
    command: GameCommand,
    documents: Vec<PathBuf>,
    log: PathBuf,
}

impl Game {
    pub(in crate::play) fn find(
        app: &tauri::AppHandle,
        root: &Path,
        executable: PathBuf,
    ) -> Result<Self> {
        // The game loads the files of the profile from here.
        let cache = app.path().app_cache_dir().explain()?;
        let command = runner::command(root, &executable, &cache)?;
        Self::with(app, executable, command)
    }

    /// The launcher of a bottle starts the game that has this address.
    #[cfg(target_os = "macos")]
    pub(in crate::play) fn in_launcher(
        app: &tauri::AppHandle,
        root: &Path,
        executable: PathBuf,
        address: &str,
    ) -> Result<Self> {
        let command = runner::in_bottle(root, vec!["start".into(), address.into()])?;
        Self::with(app, executable, command)
    }

    fn with(app: &tauri::AppHandle, executable: PathBuf, mut command: GameCommand) -> Result<Self> {
        let documents = disk(&command).map_or_else(Vec::new, |disk| documents(&disk));
        let overrides = ("WINEDLLOVERRIDES", WINE_OVERRIDES.into());
        command.variables.push(overrides);
        let directory = executable
            .parent()
            .ok_or("El ejecutable no tiene carpeta")?;
        let command = command.for_system(directory);
        Ok(Self {
            executable,
            command,
            documents,
            log: app.path().app_log_dir().explain()?.join(LOG),
        })
    }

    /// The folders where the game may keep its saves.
    pub(in crate::play) fn documents(&self) -> &[PathBuf] {
        &self.documents
    }

    pub(in crate::play) fn start(&self, saves: Option<&Session>) -> Result<()> {
        let mut command = Command::new(&self.command.program);
        #[cfg(target_os = "linux")]
        crate::system::app_image::hide_from(&mut command);
        if let Some(directory) = self.executable.parent() {
            command.current_dir(directory);
        }
        let (output, errors) = self.outputs();
        let mut wine = command
            .args(&self.command.arguments)
            .envs(self.command.variables.iter().cloned())
            .stdin(Stdio::null())
            .stdout(output)
            .stderr(errors)
            // The game goes on when the application is closed.
            .process_group(0)
            .spawn()
            .map_err(|error| format!("No se pudo iniciar el juego: {error}"))?;
        std::thread::sleep(FIRST_LOOK);
        if let Some(status) = wine.try_wait().explain()?
            && !status.success()
        {
            return Err(format!(
                "{} could not start the game. Details: {}",
                runner::NAME,
                self.log.display()
            ));
        }
        crate::play::game_exit::watch(Some(wine.id()), &self.executable, saves);
        let _ = std::thread::spawn(move || {
            let _ = wine.wait();
        });
        Ok(())
    }

    fn outputs(&self) -> (Stdio, Stdio) {
        let folder = self.log.parent();
        let created = folder.is_some_and(|folder| std::fs::create_dir_all(folder).is_ok());
        let files = created
            .then(|| File::create(&self.log).ok())
            .flatten()
            .and_then(|file| Some((file.try_clone().ok()?, file)));
        match files {
            Some((output, errors)) => (output.into(), errors.into()),
            None => (Stdio::null(), Stdio::null()),
        }
    }
}

/// The disk `C:` of the Windows where the command runs.
fn disk(command: &GameCommand) -> Option<PathBuf> {
    let variable = |name| {
        let mut variables = command.variables.iter();
        variables
            .find(|(one, _)| *one == name)
            .map(|(_, value)| value)
    };
    #[cfg(target_os = "macos")]
    if let Some(name) = variable("CX_BOTTLE") {
        let bottles = moogle_crossover::Bottle::all(&crate::system::host::current_host());
        let bottle = bottles.into_iter().find(|bottle| bottle.name() == *name)?;
        return Some(bottle.disk());
    }
    let folder = variable("STEAM_COMPAT_DATA_PATH").or_else(|| variable("WINEPREFIX"))?;
    // Proton has its Windows one folder further in.
    let disks = ["pfx/drive_c", "drive_c"].map(|disk| Path::new(folder).join(disk));
    disks.into_iter().find(|disk| disk.is_dir())
}

/// The documents of each person of that Windows.
fn documents(disk: &Path) -> Vec<PathBuf> {
    let people = std::fs::read_dir(disk.join("users")).into_iter().flatten();
    people
        .filter_map(|person| Some(person.ok()?.path()))
        .filter(|person| person.file_name().is_some_and(|name| name != "Public"))
        .map(|person| person.join("Documents"))
        .filter(|documents| documents.is_dir())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn command(variables: Vec<(&'static str, std::ffi::OsString)>) -> GameCommand {
        GameCommand {
            program: "wine".into(),
            arguments: Vec::new(),
            variables,
            flatpak: None,
        }
    }

    #[test]
    fn the_documents_are_the_ones_of_the_windows_of_the_game() {
        let temp = tempfile::tempdir().unwrap();
        let proton = temp.path().join("compatdata/2552430");
        let wine = temp.path().join("prefix");
        for (disk, person) in [(proton.join("pfx"), "steamuser"), (wine.clone(), "player")] {
            for name in [person, "Public"] {
                let person = disk.join("drive_c/users").join(name);
                std::fs::create_dir_all(person.join("Documents")).unwrap();
            }
        }
        let found = |variables| disk(&command(variables)).map(|disk| documents(&disk));
        assert_eq!(
            found(vec![("STEAM_COMPAT_DATA_PATH", proton.clone().into())]).unwrap(),
            [proton.join("pfx/drive_c/users/steamuser/Documents")]
        );
        assert_eq!(
            found(vec![("WINEPREFIX", wine.clone().into())]).unwrap(),
            [wine.join("drive_c/users/player/Documents")]
        );
        assert_eq!(found(vec![("WINEPREFIX", temp.path().into())]), None);
        assert_eq!(found(Vec::new()), None);
    }
}
