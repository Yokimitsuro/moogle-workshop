//! Mods that their authors published on GitHub with the topics `moogle-workshop`
//! and the game. Adding one goes through the same review as any other link. The mods of
//! Nexus are only a page in the browser.

pub(crate) mod commands;
mod listing;
pub(crate) mod nexus;

type Result<T> = std::result::Result<T, String>;
pub(crate) type Listing = crate::github::recent::Recent<listing::Catalog>;
