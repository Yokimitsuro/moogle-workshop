//! The scripts and the plugins of a mod. LuaBackend and Panacea load them from their own folders.

use moogle_adapter_pc::lua_backend::PluginFile;

const MAX_SCRIPT: u64 = 256 * 1024;

/// `None` when the file is not in one of those folders, and `Some(false)` when nothing loads it.
pub(super) fn is_loaded(target: &str, size: u64) -> Option<bool> {
    let target = target.to_ascii_lowercase();
    let (folder, name) = target.split_once('/')?;
    let extension = name.rsplit_once('.').map_or("", |(_, extension)| extension);
    let limit = match (folder, name.strip_prefix("io_packages/"), extension) {
        ("scripts", None, "lua") if !name.contains('/') => MAX_SCRIPT,
        ("scripts", Some(_), "lua") => MAX_SCRIPT,
        ("scripts", Some(_), "dll") => PluginFile::Code.max_size(),
        ("scripts", Some(_), "txt" | "json") => PluginFile::Settings.max_size(),
        ("scripts", ..) => 0,
        ("dll" | "dlls", ..) => PluginFile::of(name).map_or(0, PluginFile::max_size),
        _ => return None,
    };
    Some((1..=limit).contains(&size))
}

#[cfg(test)]
mod tests {
    use super::is_loaded;

    #[test]
    fn only_the_files_that_something_loads_are_accepted() {
        for (path, expected) in [
            ("scripts/camera.lua", Some(true)),
            ("Scripts/io_packages/lib/core.lua", Some(true)),
            ("scripts/io_packages/core.dll", Some(true)),
            ("dll/plugin.dll", Some(true)),
            ("dll/plugin.ini", Some(true)),
            ("dll/looks/first.dds", Some(true)),
            ("scripts/old/camera.lua", Some(false)),
            ("scripts/notes.txt", Some(false)),
            ("dll/setup.exe", Some(false)),
            ("obj/camera.lua", None),
            ("camera.lua", None),
        ] {
            assert_eq!(is_loaded(path, 10), expected, "{path}");
        }
        assert_eq!(is_loaded("scripts/empty.lua", 0), Some(false));
        assert_eq!(is_loaded("scripts/large.lua", 1024 * 1024), Some(false));
    }
}
