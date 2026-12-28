//! Runs Lua scripts with limits, and only with what the person allowed.
//!
//! A script can hang, so it must run in the worker process and not in the interface.

mod functions;
mod grant;
mod host;
mod interpreter;
mod runtime;
pub mod supervisor;
#[cfg(test)]
mod tests;
pub mod worker;

pub use grant::{Binding, Grant, Permissions};
pub use host::Host;
pub use interpreter::{MAX_SOURCE_BYTES, validate_source};
pub use runtime::ScriptRuntime;
