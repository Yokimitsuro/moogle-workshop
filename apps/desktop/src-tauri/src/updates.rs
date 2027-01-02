//! Updates of the application itself.

use std::ffi::OsString;
use std::path::Path;
use tauri::{Manager as _, Wry, plugin::TauriPlugin};

/// On Windows an update is an installer. Without this it would use its own folder, and
/// a copy of the program in another folder would stay old.
pub(crate) fn plugin() -> TauriPlugin<Wry, tauri_plugin_updater::Config> {
    let builder = tauri_plugin_updater::Builder::new();
    let folder = std::env::current_exe()
        .ok()
        .and_then(|program| same_folder(&program));
    match folder {
        Some(folder) if cfg!(windows) => builder.installer_arg(folder).build(),
        _ => builder.build(),
    }
}

/// The installer needs this argument at the end and without quotes, also with spaces.
fn same_folder(program: &Path) -> Option<OsString> {
    let mut argument = OsString::from("/D=");
    argument.push(program.parent()?);
    Some(argument)
}

/// What cannot stop halfway: the files of a game, or the folder of the mods.
pub(crate) fn must_stay_open(app: &tauri::AppHandle) -> bool {
    app.state::<crate::play::Jobs>().busy()
        || app.state::<crate::khmelonmix::Jobs>().busy()
        || app.state::<crate::imports::Jobs>().must_finish()
}

/// An update closes the application, so it has to wait for everything.
#[tauri::command]
pub(crate) fn ready_to_update(app: tauri::AppHandle) -> Result<(), String> {
    if must_stay_open(&app) || app.state::<crate::imports::Jobs>().is_busy() {
        return Err("Wait until the work in progress ends before updating.".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_update_goes_to_the_folder_of_the_program() {
        let folder = Path::new("Games and tools").join("Moogle");
        let argument = same_folder(&folder.join("moogle-workshop-desktop.exe")).unwrap();
        assert_eq!(argument, format!("/D={}", folder.display()).as_str());
    }
}
