//! Reads the saves of the games, changes them, and moves them between a computer and a console.
//!
//! Only the bytes of what the player changes are written. Everything else stays as it was, also
//! what nobody knows what it is for.

mod archive;
mod backups;
mod bytes;
mod error;
mod field;
mod games;
mod kind;
mod lock;
mod names;
mod saves;
#[cfg(test)]
mod tests;

pub use backups::Backups;
pub use error::EditError;
pub use field::{Changes, Choice, FieldView, SectionView};
pub use games::Summary;
pub use kind::{Kind, Problem};
pub use saves::{SaveFile, Slot, Target};
