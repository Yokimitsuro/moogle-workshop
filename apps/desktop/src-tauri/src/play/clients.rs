use std::path::Path;

use super::Result;

const NO_PROGRAMS: &str = "No process information available; installation is blocked.";

/// The ports have their own folder, so only their own program matters. Melody of Memory is the
/// same, because the Epic launcher has to be open to start it. For the others,
/// games must be closed. Steam may stay open; the Epic launcher may too when
/// Steam's manifest proves that `root` belongs to Steam.
pub(crate) fn require_stopped_clients(root: &Path) -> Result<()> {
    let programs = running()?;
    if let Some(port) = moogle_adapter_ports::game_at(root) {
        return require_closed_port(&programs, port);
    }
    let steam_owned = matches!(
        moogle_store_steam::ensure_installation_idle(root),
        Ok(Some(_))
    );
    require_closed_games(&programs, steam_owned)
}

/// The emulators and the ports, by the start of the name of their program.
const OTHERS_WITH_SAVES: [&str; 22] = [
    "pcsx2",
    "rpcs3",
    "ppsspp",
    "shadps4",
    "melonds",
    "desmume",
    "mgba",
    "visualboyadvance",
    "vbam",
    "retroarch",
    "citra",
    "azahar",
    "lime3ds",
    "ryujinx",
    "yuzu",
    "suyu",
    "sudachi",
    "citron",
    "torzu",
    "eden",
    "khdays-native",
    "recoded pc",
];

/// An open game would write its own saves over the ones that change.
pub(super) fn require_closed_for_saves() -> Result<()> {
    let programs = running()?;
    require_closed_games(&programs, true)?;
    require_closed_others(&programs)
}

pub(super) fn require_closed_others(programs: &[String]) -> Result<()> {
    let has_saves = |program: &&String| {
        let name = program.to_ascii_lowercase();
        let mut others = OTHERS_WITH_SAVES.iter();
        others.any(|start| name.starts_with(start))
    };
    match programs.iter().find(has_saves) {
        Some(program) => Err(close_first(program)),
        None => Ok(()),
    }
}

fn running() -> Result<Vec<String>> {
    moogle_process_memory::running_programs()
        .map_err(|error| format!("Could not verify that the game is stopped: {error}"))
}

/// The same for a folder of KHMelonMix. On a Mac its program has another name, and the other
/// games never use its folder.
pub(crate) fn require_closed_emulator(root: &Path) -> Result<()> {
    #[cfg(not(target_os = "macos"))]
    {
        require_stopped_clients(root)
    }
    #[cfg(target_os = "macos")]
    {
        let _ = root;
        if running()?.iter().any(|name| name == "melonDS") {
            return Err(close_first("KHMelonMix"));
        }
        Ok(())
    }
}

/// KHMelonMix alone. Its saves can be in the folder of the mods.
pub(crate) fn require_closed_melon_mix() -> Result<()> {
    match running()?.iter().find(|name| is_melon_mix(name)) {
        Some(_) => Err(close_first("KHMelonMix")),
        None => Ok(()),
    }
}

fn is_melon_mix(program: &str) -> bool {
    let program = program.to_ascii_lowercase();
    let is_mac = cfg!(target_os = "macos") && program == "melonds";
    is_mac || ["melonmix.exe", "melonmix.appimage", "melonmix"].contains(&program.as_str())
}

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

pub(super) fn require_closed_games(programs: &[String], steam_owned: bool) -> Result<()> {
    if programs.is_empty() {
        return Err(NO_PROGRAMS.into());
    }
    for name in programs {
        let name = name.to_ascii_lowercase();
        if name.starts_with("kingdom hearts")
            || (!steam_owned && is_epic(&name))
            || name.starts_with("kh_")
            || is_melon_mix(&name)
        {
            return Err(close_first(&name));
        }
    }
    Ok(())
}

/// The launcher of Epic for Mac does not have these games, so it can stay open.
fn is_epic(name: &str) -> bool {
    let is_windows = !cfg!(target_os = "macos") || name.ends_with(".exe");
    is_windows && (name.starts_with("epicgames") || name.starts_with("epicwebhelper"))
}
