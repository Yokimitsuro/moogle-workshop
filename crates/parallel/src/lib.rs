//! Runs independent work on several threads while the calling thread keeps
//! reporting progress and can stop it.

mod map;
#[cfg(test)]
mod tests;

pub use map::{Failure, Stop, map};
