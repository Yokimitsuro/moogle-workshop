//! Reads and writes the memory of a game that the application started, and lists the running
//! programs. The scripts do not have direct access to this.
#![deny(unsafe_code)]

#[cfg(windows)]
#[allow(unsafe_code)]
mod image;
#[cfg(windows)]
#[allow(unsafe_code)]
mod memory;
mod policy;
#[cfg(windows)]
#[allow(unsafe_code)]
mod process;
#[cfg(any(windows, target_os = "linux", target_os = "macos"))]
mod programs;
#[cfg(test)]
mod tests;

#[cfg(windows)]
pub use memory::ProcessMemory;
pub use policy::{MAX_TRANSFER, MemoryPolicy, MemoryRange};
#[cfg(any(windows, target_os = "linux", target_os = "macos"))]
pub use programs::{Program, programs, running_programs};
#[cfg(any(windows, target_os = "linux"))]
pub use programs::{end_program, runs_from};
#[cfg(windows)]
pub use programs::{open_program, wait_for_exit};
