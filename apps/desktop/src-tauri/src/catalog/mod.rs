//! Mods that their authors published on GitHub with the topics `moogle-workshop`
//! and the game. Adding one goes through the same review as any other link. The mods of
//! Nexus are only a page in the browser.

pub(crate) mod commands;
mod github;
mod listing;
pub(crate) mod nexus;
#[cfg(test)]
mod tests;

pub use commands::Listing;

type Result<T> = std::result::Result<T, String>;
