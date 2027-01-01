use std::path::{Path, PathBuf};
use std::process::Command;

use tauri::Manager as _;

use crate::play::Result;
use crate::play::saves::Session;

/// The folders where the games may keep their saves. Here all of them use the same one.
pub(crate) fn documents_of(app: &tauri::AppHandle, _: &[PathBuf]) -> Vec<PathBuf> {
    app.path().document_dir().into_iter().collect()
}

/// A game that is ready to start.
pub(in crate::play) struct Game {
    executable: PathBuf,
    documents: Option<PathBuf>,
}

impl Game {
    pub(in crate::play) fn find(
        app: &tauri::AppHandle,
        _: &Path,
        executable: PathBuf,
    ) -> Result<Self> {
        Ok(Self {
            executable,
            documents: app.path().document_dir().ok(),
        })
    }

    /// The folders where the game may keep its saves.
    pub(in crate::play) fn documents(&self) -> &[PathBuf] {
        self.documents.as_slice()
    }

    pub(in crate::play) fn start(&self, saves: Option<&Session>) -> Result<()> {
        let directory = self
            .executable
            .parent()
            .ok_or("El ejecutable no tiene carpeta")?;
        let mut child = Command::new(&self.executable)
            .current_dir(directory)
            .spawn()
            .map_err(|error| format!("No se pudo iniciar el juego: {error}"))?;
        crate::play::game_exit::watch(Some(child.id()), &self.executable, saves);
        let _ = std::thread::spawn(move || {
            let _ = child.wait();
        });
        Ok(())
    }
}
