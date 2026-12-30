//! Programs to make mods. Their authors publish them on GitHub with the topics
//! `moogle-workshop-tool` and the game. The ones with a `tool.yml` can be installed.

pub(crate) mod commands;
mod open;
mod prepare;
mod versions;

pub(crate) use prepare::{PreparedTool, prepare};

type Result<T> = std::result::Result<T, String>;
pub(crate) type Listing = crate::github::recent::Recent<commands::ToolCatalog>;
