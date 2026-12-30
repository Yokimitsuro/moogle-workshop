//! Outside Windows the games run in a version of Wine. `runner` knows which one.

use moogle_adapter_pc::lua_backend::WINE_OVERRIDES;
use moogle_domain::GameCommand;
use std::fs::File;
use std::os::unix::process::CommandExt as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;
use tauri::Manager as _;

use super::runner;
use crate::play::{Explain as _, Result};

/// What Wine says of the last game, to find out why one does not start.
const LOG: &str = "last-game.log";
/// Wine ends at once when it cannot start.
const FIRST_LOOK: Duration = Duration::from_secs(2);

/// A game that is ready to start.
pub(in crate::play) struct Game {
    executable: PathBuf,
    command: GameCommand,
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
        let overrides = ("WINEDLLOVERRIDES", WINE_OVERRIDES.into());
        command.variables.push(overrides);
        let directory = executable
            .parent()
            .ok_or("El ejecutable no tiene carpeta")?;
        let command = command.for_system(directory);
        Ok(Self {
            executable,
            command,
            log: app.path().app_log_dir().explain()?.join(LOG),
        })
    }

    pub(in crate::play) fn start(&self) -> Result<()> {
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
        crate::play::game_exit::watch(wine.id(), &self.executable);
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
