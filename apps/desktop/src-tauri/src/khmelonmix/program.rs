//! Starts the program. On Linux it is an AppImage.

use std::path::Path;
use std::process::Command;

use super::Result;

/// On Linux a downloaded file cannot be run until it is allowed.
pub(super) fn allow_to_run(program: &Path) -> Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let mut permissions = std::fs::metadata(program)
            .map_err(|error| error.to_string())?
            .permissions();
        permissions.set_mode(permissions.mode() | 0o755);
        std::fs::set_permissions(program, permissions).map_err(|error| error.to_string())?;
    }
    #[cfg(not(unix))]
    let _ = program;
    Ok(())
}

pub(super) fn start(program: &Path, rom: &Path) -> Result<()> {
    allow_to_run(program)?;
    let folder = program
        .parent()
        .ok_or("Invalid KHMelonMix executable path")?;
    let command = || {
        let mut command = Command::new(program);
        crate::app_image::hide_from(&mut command);
        command.current_dir(folder).arg("-f").arg(rom);
        command
    };
    #[cfg(target_os = "linux")]
    {
        start_app_image(&command)
    }
    #[cfg(not(target_os = "linux"))]
    {
        command().spawn().map_err(|error| error.to_string())?;
        Ok(())
    }
}

/// Some systems cannot open an AppImage directly, but all of them can after extracting it.
#[cfg(target_os = "linux")]
fn start_app_image(command: &dyn Fn() -> Command) -> Result<()> {
    use std::os::unix::process::CommandExt as _;
    use std::time::Duration;

    /// An AppImage ends at once when the system cannot open it.
    const FIRST_LOOK: Duration = Duration::from_secs(1);
    let start = |extract: bool| {
        let mut command = command();
        if extract {
            command.env("APPIMAGE_EXTRACT_AND_RUN", "1");
        }
        // The game goes on when the application is closed.
        command
            .process_group(0)
            .spawn()
            .map_err(|error| error.to_string())
    };
    let mut game = start(false)?;
    std::thread::sleep(FIRST_LOOK);
    let ended = game.try_wait().map_err(|error| error.to_string())?;
    if ended.is_some_and(|status| !status.success()) {
        game = start(true)?;
    }
    let _ = std::thread::spawn(move || {
        let _ = game.wait();
    });
    Ok(())
}
