use std::path::{Path, PathBuf};

use crate::play::Result;

/// The games cannot be started on this system yet.
pub(in crate::play) struct Game;

impl Game {
    pub(in crate::play) fn find(_: &tauri::AppHandle, _: &Path, _: PathBuf) -> Result<Self> {
        Err("Starting games on macOS is not supported yet.".into())
    }

    pub(in crate::play) fn start(&self) -> Result<()> {
        Ok(())
    }
}
