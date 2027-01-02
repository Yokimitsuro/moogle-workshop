//! The encrypted files of Melody of Memory. The ones of Unity need the password of the game, which
//! the person must have. It is not here.

mod cipher;
mod password;

use thiserror::Error;

pub use cipher::{decrypt, encrypt, is_open, open};
pub use password::Password;

/// The size of the key and of each encrypted piece.
const BLOCK: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum Error {
    #[error("this is not a key")]
    NotAKey,
    #[error("this is not the key of the game")]
    WrongKey,
}
