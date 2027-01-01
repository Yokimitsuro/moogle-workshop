//! Starts the games.

#[cfg(target_os = "linux")]
#[path = "linux.rs"]
mod runner;
#[cfg(target_os = "macos")]
#[path = "mac.rs"]
mod runner;
#[cfg(unix)]
#[path = "wine.rs"]
mod system;
#[cfg(windows)]
#[path = "windows.rs"]
mod system;

pub(super) use system::Game;
pub(crate) use system::documents_of;
