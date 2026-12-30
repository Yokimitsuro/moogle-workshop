//! Programs to make mods. Their authors publish them on GitHub with the topics
//! `moogle-workshop-tool` and the game. The ones with a `tool.yml` can be installed.

pub(crate) mod commands;
mod open;
mod prepare;
pub(crate) mod storage;
mod versions;

use moogle_modding_tools::Relocation;
pub(crate) use open::open as open_program;
pub(crate) use prepare::{PreparedTool, prepare};

type Result<T> = std::result::Result<T, String>;
pub(crate) type Listing = crate::github::recent::Recent<commands::ToolCatalog>;
