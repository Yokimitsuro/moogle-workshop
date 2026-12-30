#[cfg(any(windows, target_os = "linux"))]
use moogle_product_catalog::MELODY;
use std::path::Path;

use super::Result;

#[cfg(any(windows, target_os = "linux", test))]
const NO_PROGRAMS: &str = "No process information available; installation is blocked.";

/// The ports have their own folder, so only their own program matters. For the others,
/// games must be closed. Steam may stay open; the Epic launcher may too when
/// Steam's manifest proves that `root` belongs to Steam.
pub(crate) fn require_stopped_clients(root: &Path) -> Result<()> {
    #[cfg(any(windows, target_os = "linux"))]
    {
        let programs = moogle_process_memory::running_programs()
            .map_err(|error| format!("Could not verify that the game is stopped: {error}"))?;
        let port = moogle_adapter_ports::game_at(root).filter(|game| *game != MELODY);
        if let Some(port) = port {
            return require_closed_port(&programs, port);
        }
        let steam_owned = matches!(
            moogle_store_steam::ensure_installation_idle(root),
            Ok(Some(_))
        );
        require_closed_games(&programs, steam_owned)
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = root;
        Err("Installing mods on macOS is not supported yet.".into())
    }
}

/// The same for a folder of KHMelonMix. On a Mac it is the only program with mods.
pub(crate) fn require_closed_emulator(root: &Path) -> Result<()> {
    #[cfg(not(target_os = "macos"))]
    {
        require_stopped_clients(root)
    }
    #[cfg(target_os = "macos")]
    {
        let _ = root;
        let programs = moogle_process_memory::running_programs()
            .map_err(|error| format!("Could not verify that the game is stopped: {error}"))?;
        if programs.iter().any(|name| name == "melonDS") {
            return Err(close_first("KHMelonMix"));
        }
        Ok(())
    }
}

#[cfg(any(windows, target_os = "linux", test))]
pub(super) fn require_closed_port(programs: &[String], game: &str) -> Result<()> {
    if programs.is_empty() {
        return Err(NO_PROGRAMS.into());
    }
    let program = moogle_adapter_ports::program_of(game).ok_or("Unknown game")?;
    if programs
        .iter()
        .any(|name| name.eq_ignore_ascii_case(program))
    {
        return Err(close_first(program));
    }
    Ok(())
}

fn close_first(program: &str) -> String {
    format!(
        "Close {program} before preparing mods. Keep the game closed until preparation finishes. Steam can remain open."
    )
}

#[cfg(any(windows, target_os = "linux", test))]
pub(super) fn require_closed_games(programs: &[String], steam_owned: bool) -> Result<()> {
    if programs.is_empty() {
        return Err(NO_PROGRAMS.into());
    }
    for name in programs {
        let name = name.to_ascii_lowercase();
        if name.starts_with("kingdom hearts")
            || (!steam_owned
                && (name.starts_with("epicgames") || name.starts_with("epicwebhelper")))
            || name.starts_with("kh_")
            || ["melonmix.exe", "melonmix.appimage", "melonmix"].contains(&name.as_str())
        {
            return Err(close_first(&name));
        }
    }
    Ok(())
}
