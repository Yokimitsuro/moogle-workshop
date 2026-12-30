//! Starts other programs. They go on when the application is closed.

use std::path::Path;
#[cfg(unix)]
use std::process::Command;

/// Outside Windows a downloaded file cannot be run until it is allowed.
pub(crate) fn allow_to_run(program: &Path) -> Result<(), String> {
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

#[cfg(unix)]
pub(crate) fn start_apart(command: &mut Command) -> Result<(), String> {
    let mut program = spawn_apart(command)?;
    let _ = std::thread::spawn(move || program.wait());
    Ok(())
}

#[cfg(unix)]
fn spawn_apart(command: &mut Command) -> Result<std::process::Child, String> {
    use std::os::unix::process::CommandExt as _;
    command
        .process_group(0)
        .spawn()
        .map_err(|error| error.to_string())
}

/// Some systems cannot open an AppImage directly, but all of them can after extracting it.
#[cfg(target_os = "linux")]
pub(crate) fn start_app_image(command: &dyn Fn() -> Command) -> Result<(), String> {
    use std::time::Duration;

    /// An AppImage ends at once when the system cannot open it.
    const FIRST_LOOK: Duration = Duration::from_secs(1);
    let mut program = spawn_apart(&mut command())?;
    std::thread::sleep(FIRST_LOOK);
    let ended = program.try_wait().map_err(|error| error.to_string())?;
    if ended.is_some_and(|status| !status.success()) {
        program = spawn_apart(command().env("APPIMAGE_EXTRACT_AND_RUN", "1"))?;
    }
    let _ = std::thread::spawn(move || program.wait());
    Ok(())
}
