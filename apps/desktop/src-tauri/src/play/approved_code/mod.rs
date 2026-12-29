//! Remembers the external code a person has authorised.
//!
//! Each entry is one exact file (SHA-256) for one game, so a new version is
//! reviewed again. If this file is missing or damaged, nothing is approved.

pub(crate) mod commands;
mod review;
mod store;
#[cfg(test)]
mod tests;

pub use review::ReviewedMod;
pub(crate) use review::{ExternalCode, Review, external_code, mod_libraries};
pub(crate) use store::{ApprovedCode, store};
