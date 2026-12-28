//! How the commands write paths, progress and results.

use moogle_adapter_pc::BuildEvent;
use std::path::Path;
use std::time::{Duration, Instant};

pub fn yes_no(value: bool) -> &'static str {
    if value { "yes" } else { "no" }
}

/// A path without the `\\?\` that Windows adds.
pub fn display_path(path: &Path) -> String {
    let display = path.to_string_lossy();
    if !cfg!(target_os = "windows") {
        return display.into_owned();
    }
    let windows = display.replace('/', "\\");
    if let Some(share) = windows.strip_prefix(r"\\?\UNC\") {
        return format!(r"\\{share}");
    }
    windows.strip_prefix(r"\\?\").unwrap_or(&windows).to_owned()
}

/// Writes the progress once a second.
pub fn progress() -> impl FnMut(BuildEvent) -> bool {
    let mut last = None::<Instant>;
    move |event| {
        if last.is_none_or(|last| last.elapsed() >= Duration::from_secs(1)) {
            eprintln!(
                "{}: {} / {} bytes or entries",
                event.phase, event.completed, event.total
            );
            last = Some(Instant::now());
        }
        true
    }
}
