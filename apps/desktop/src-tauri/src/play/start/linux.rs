//! On Linux the games run with the Proton that Steam uses for them.

use moogle_adapter_pc::lua_backend::WINE_OVERRIDES;
use moogle_process_memory::running_programs;
use moogle_store_steam::{GameCommand, proton_command};
use std::fs::File;
use std::os::unix::process::CommandExt as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;
use tauri::Manager as _;

use super::environment::without_app_image;
use crate::play::{Explain as _, Result};

/// What Proton says of the last game, to find out why one does not start.
const LOG: &str = "last-game.log";
/// Proton ends at once when it cannot start.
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
        let command = proton_command(root, &executable, &[&cache]).explain()?;
        if !running_programs()?.iter().any(|name| name == "steam") {
            return Err("Open Steam before playing. The games need it on Linux.".into());
        }
        Ok(Self {
            executable,
            command,
            log: app.path().app_log_dir().explain()?.join(LOG),
        })
    }

    pub(in crate::play) fn start(&self) -> Result<()> {
        let mut command = Command::new(&self.command.program);
        for (name, value) in without_app_image(std::env::vars_os()) {
            match value {
                Some(value) => command.env(name, value),
                None => command.env_remove(name),
            };
        }
        if let Some(directory) = self.executable.parent() {
            command.current_dir(directory);
        }
        let (output, errors) = self.outputs();
        let mut proton = command
            .args(&self.command.arguments)
            .envs(self.command.variables.iter().cloned())
            .env("WINEDLLOVERRIDES", WINE_OVERRIDES)
            .stdin(Stdio::null())
            .stdout(output)
            .stderr(errors)
            // The game goes on when the application is closed.
            .process_group(0)
            .spawn()
            .map_err(|error| format!("No se pudo iniciar el juego: {error}"))?;
        std::thread::sleep(FIRST_LOOK);
        if let Some(status) = proton.try_wait().explain()?
            && !status.success()
        {
            return Err(format!(
                "Proton could not start the game. Details: {}",
                self.log.display()
            ));
        }
        crate::play::game_exit::watch(proton.id(), &self.executable);
        let _ = std::thread::spawn(move || {
            let _ = proton.wait();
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
