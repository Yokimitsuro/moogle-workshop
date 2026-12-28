//! The background pictures of the themes.
//!
//! The application does not include any picture of the games. It takes them from the launcher
//! of an installed collection, from the files of Steam or from a public address, and keeps a
//! copy.

mod artwork;
mod catalog;
mod error;
mod files;
mod launcher;
mod picture;
mod public;
#[cfg(test)]
mod tests;
mod tim2;

pub use artwork::{Artwork, cached, load};
pub use catalog::{Asset, Crop, LauncherArt, PublicArt, PublicSource, THEME_ART, ThemeArt};
pub use error::ArtError;
