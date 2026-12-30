//! The program of CrossOver that runs the ones of Windows.

use std::path::PathBuf;

const APPLICATIONS: [&str; 2] = ["CrossOver.app", "CrossOver Preview.app"];
const PROGRAM: &str = "Contents/SharedSupport/CrossOver/bin/wine";

pub(crate) fn find_program() -> Option<PathBuf> {
    let system = PathBuf::from("/Applications");
    let own = dirs::home_dir().map(|home| home.join("Applications"));
    [Some(system), own]
        .into_iter()
        .flatten()
        .flat_map(|folder| APPLICATIONS.map(|name| folder.join(name).join(PROGRAM)))
        .find(|program| program.is_file())
}
