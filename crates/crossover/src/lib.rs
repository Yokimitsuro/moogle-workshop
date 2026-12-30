//! On a Mac, CrossOver runs the Windows games. It keeps them in folders called bottles, and each
//! one has its own Windows disk.

mod bottle;
mod program;

pub use bottle::{Bottle, real_path};
