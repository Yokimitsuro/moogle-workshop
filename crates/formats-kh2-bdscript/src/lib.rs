//! Independent, bounded assembler for the public KH2 BDX script format.

mod compile;
mod emit;
mod error;
mod instructions;
mod layout;
mod limits;
mod parser;
mod statement;
#[cfg(test)]
mod tests;
mod values;

pub use compile::compile_bdscript;
pub use error::BdScriptError;
pub use limits::{MAX_BINARY_BYTES, MAX_SOURCE_BYTES, MAX_TOTAL_SOURCE_BYTES};
