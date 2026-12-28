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
#[cfg(windows)]
#[allow(unsafe_code)]
mod running;
#[cfg(test)]
mod tests;

#[cfg(windows)]
pub use memory::ProcessMemory;
pub use policy::{MAX_TRANSFER, MemoryPolicy, MemoryRange};
#[cfg(windows)]
pub use running::{Program, end_program, program_path, programs, running_programs, wait_for_exit};
