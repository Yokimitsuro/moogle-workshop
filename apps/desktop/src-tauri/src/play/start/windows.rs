use std::path::{Path, PathBuf};
use std::process::Command;

use crate::play::Result;

/// A game that is ready to start.
pub(in crate::play) struct Game {
    executable: PathBuf,
}

impl Game {
    pub(in crate::play) fn find(
        _: &tauri::AppHandle,
        _: &Path,
        executable: PathBuf,
    ) -> Result<Self> {
        Ok(Self { executable })
    }

    pub(in crate::play) fn start(&self) -> Result<()> {
        let directory = self
            .executable
            .parent()
            .ok_or("El ejecutable no tiene carpeta")?;
        let mut child = Command::new(&self.executable)
            .current_dir(directory)
            .spawn()
            .map_err(|error| format!("No se pudo iniciar el juego: {error}"))?;
        crate::play::game_exit::watch(child.id(), &self.executable);
        let _ = std::thread::spawn(move || {
            let _ = child.wait();
        });
        Ok(())
    }
}
