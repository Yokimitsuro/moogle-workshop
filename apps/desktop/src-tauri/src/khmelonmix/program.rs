//! Starts the program. On Linux it is an AppImage, and on macOS an application folder.

use std::path::Path;
use std::process::Command;

use super::Result;
use super::paths::ASSETS_DIRECTORY;

/// The folder of the installation. On macOS the program is inside `MelonMix.app`.
pub(super) fn folder_of(program: &Path) -> Result<&Path> {
    let is_application = |folder: &&Path| folder.extension().is_some_and(|end| end == "app");
    let application = program.ancestors().find(is_application);
    let folder = application.unwrap_or(program).parent();
    folder.ok_or_else(|| "Invalid KHMelonMix executable path".into())
}

pub(super) fn start(program: &Path, rom: &Path) -> Result<()> {
    crate::system::programs::allow_to_run(program)?;
    let folder = folder_of(program)?;
    let command = || {
        let mut command = Command::new(program);
        crate::system::app_image::hide_from(&mut command);
        command.current_dir(folder).arg("-f").arg(rom);
        if cfg!(target_os = "macos") {
            // It would look for them inside `MelonMix.app`.
            command.env("MELON_MIX_ASSETS", folder.join(ASSETS_DIRECTORY));
        }
        command
    };
    #[cfg(target_os = "linux")]
    {
        crate::system::programs::start_app_image(&command)
    }
    #[cfg(target_os = "macos")]
    {
        crate::system::programs::start_apart(&mut command())
    }
    #[cfg(windows)]
    {
        command().spawn().map_err(|error| error.to_string())?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_folder_has_the_program_or_its_application() {
        let folder = Path::new("games/KHMelonMix");
        for program in ["MelonMix.exe", "MelonMix.app/Contents/MacOS/melonDS"] {
            assert_eq!(folder_of(&folder.join(program)).unwrap(), folder);
        }
    }
}
