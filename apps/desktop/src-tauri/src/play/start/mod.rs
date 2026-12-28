//! Starts the games.

#[cfg(any(target_os = "linux", test))]
mod environment;
#[cfg(target_os = "linux")]
#[path = "linux.rs"]
mod system;
#[cfg(windows)]
#[path = "windows.rs"]
mod system;
#[cfg(not(any(windows, target_os = "linux")))]
#[path = "other.rs"]
mod system;

pub(super) use system::Game;
