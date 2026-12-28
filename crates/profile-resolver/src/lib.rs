//! Decides the order of the mods of a profile, and finds what they need.

mod order;
mod report;
mod resolve;
#[cfg(test)]
mod tests;

pub use report::{ResolutionIssue, ResolutionReport, ResolvedSelection};
pub use resolve::{ProfileResolver, ResolverError};
