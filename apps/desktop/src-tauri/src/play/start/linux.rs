//! On Linux the games run with the Proton that Steam uses for them, or with the Wine that
//! Heroic uses for the ones of Epic.

use moogle_adapter_pc::lua_backend::WINE_OVERRIDES;
use moogle_domain::{Flatpak, GameCommand};
use moogle_process_memory::running_programs;
use moogle_store_epic::{DiscoveryLimits, discover_epic_auto, heroic_command};
use moogle_store_steam::{ProtonError, proton_command};
use std::fs::File;
use std::os::unix::process::CommandExt as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;
use tauri::Manager as _;

use crate::host::current_host;
use crate::play::{Explain as _, Result};

/// What Proton says of the last game, to find out why one does not start.
const LOG: &str = "last-game.log";
/// Proton ends at once when it cannot start.
const FIRST_LOOK: Duration = Duration::from_secs(2);

/// The process of an application of Flatpak that is open.
fn open_application(flatpak: &Flatpak) -> Option<u32> {
    let mut command = Command::new("flatpak");
    crate::app_image::hide_from(&mut command);
    let answer = command.args(Flatpak::LIST).output().ok()?;
    flatpak.open_in(&String::from_utf8_lossy(&answer.stdout))
}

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
        let mut command = match proton_command(root, &executable, &[&cache]) {
            Err(ProtonError::NotFromSteam) => {
                let installed =
                    discover_epic_auto(current_host(), &[], &DiscoveryLimits::default());
                heroic_command(&installed, root, &executable, &[&cache]).explain()?
            }
            from_steam => {
                let mut command = from_steam.explain()?;
                let is_open = match &mut command.flatpak {
                    Some(flatpak) => {
                        flatpak.joins = open_application(flatpak);
                        flatpak.joins.is_some()
                    }
                    None => running_programs()?.iter().any(|name| name == "steam"),
                };
                if !is_open {
                    return Err("Open Steam before playing. The games need it on Linux.".into());
                }
                command
            }
        };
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
        crate::app_image::hide_from(&mut command);
        if let Some(directory) = self.executable.parent() {
            command.current_dir(directory);
        }
        let (output, errors) = self.outputs();
        let mut proton = command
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
