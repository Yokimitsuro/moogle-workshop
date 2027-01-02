//! What a mod can have in its `dll` folder.

use moogle_formats_pc_package::MAX_PAYLOAD;

use super::inputs::MAX_PLUGIN_BYTES;

const MAX_SETTINGS_BYTES: u64 = 4 * 1024 * 1024;
const SETTINGS: [&str; 5] = ["cfg", "ini", "json", "toml", "txt"];
/// Windows can start these. No plugin needs them, so they stay out.
const PROGRAMS: [&str; 17] = [
    "bat", "cmd", "com", "cpl", "exe", "hta", "jar", "js", "jse", "lnk", "msi", "pif", "ps1",
    "scr", "vbe", "vbs", "wsf",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginFile {
    /// It runs inside the game.
    Code,
    /// The plugin can change them while the game is open.
    Settings,
    /// Pictures, sounds and the rest of what a plugin reads.
    Data,
}

impl PluginFile {
    /// `None` if a mod cannot have it. `name` is its path inside the folder.
    #[must_use]
    pub fn of(name: &str) -> Option<Self> {
        let name = name.to_ascii_lowercase();
        let file = name.rsplit('/').next().unwrap_or_default();
        let extension = file.rsplit_once('.').map_or("", |(_, extension)| extension);
        match extension {
            "dll" => Some(Self::Code),
            _ if SETTINGS.contains(&extension) => Some(Self::Settings),
            _ if PROGRAMS.contains(&extension) => None,
            _ => Some(Self::Data),
        }
    }

    /// The same, for a path that starts with the folder.
    pub(crate) fn of_target(target: &str) -> Option<Self> {
        Self::of(target.strip_prefix("dll/")?)
    }

    #[must_use]
    pub fn max_size(self) -> u64 {
        match self {
            Self::Code => MAX_PLUGIN_BYTES,
            Self::Settings => MAX_SETTINGS_BYTES,
            Self::Data => MAX_PAYLOAD,
        }
    }
}
