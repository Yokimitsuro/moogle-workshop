//! Opens an installed tool from its own folder, where many of them look for their files.

use std::path::Path;

use super::Result;

#[cfg(windows)]
pub(super) fn open(program: &Path, folder: &Path) -> Result<()> {
    moogle_process_memory::open_program(program, folder)
}

#[cfg(target_os = "linux")]
pub(super) fn open(program: &Path, folder: &Path) -> Result<()> {
    use crate::programs::{allow_to_run, start_apart, start_app_image};

    allow_to_run(program)?;
    let command = || {
        let mut command = std::process::Command::new(program);
        crate::app_image::hide_from(&mut command);
        command.current_dir(folder);
        command
    };
    let is_app_image = program
        .extension()
        .is_some_and(|end| end.eq_ignore_ascii_case("appimage"));
    if is_app_image {
        start_app_image(&command)
    } else {
        start_apart(&mut command())
    }
}

#[cfg(target_os = "macos")]
pub(super) fn open(_program: &Path, _folder: &Path) -> Result<()> {
    Err("This tool has no version for this system".into())
}
