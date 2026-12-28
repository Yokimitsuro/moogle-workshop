//! Reads and changes the PC versions of the Kingdom Hearts games.
//!
//! Changed files are built in a temporary folder; the installer puts them in the game.

mod adapter;
mod archive;
mod content;
mod error;
mod game_adapters;
mod games;
mod io;
#[cfg(windows)]
pub mod lua;
pub mod lua_backend;
mod overlays;
mod pair;
mod prepare;
mod prepared;
mod progress;
mod routes;
#[cfg(test)]
mod tests;

pub use adapter::{Kh1PcAdapter, OriginalAssetProvider};
pub use error::Error;
pub(crate) use error::Result;
pub use game_adapters::{BbsPcAdapter, DddPcAdapter, Kh2PcAdapter, RecomPcAdapter};
pub use games::{BBS_GAME, DDD_EDITION, DDD_GAME, EDITION, GAME, KH2_GAME, RECOM_GAME};
pub use pair::{DecodedAssetSummary, PairSummary};
pub use prepared::{PreparedKh1Build, PreparedPcHdBuild};
pub use progress::{BuildEvent, Observer};
