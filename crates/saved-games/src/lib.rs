//! The saves that a profile has for itself. They are in the game only while it is played, and
//! then the ones of the player come back.

mod accounts;
mod cloud;
pub mod days_port;
mod error;
mod files;
pub mod microsoft;
mod place;
#[cfg(test)]
mod tests;
mod vault;

pub use accounts::{Account, accounts};
pub use error::SavesError;
pub use place::{Place, Store, can_have_own_saves};
pub use vault::{Playing, Vault};
