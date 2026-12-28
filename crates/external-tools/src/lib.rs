//! The external tools that the application can install.
//!
//! This crate only describes them and checks their files. It does not download, install or
//! run anything. A mod cannot add tools to the list.

mod archive;
mod contract;
pub mod khmelonmix;
pub mod panacea;
#[cfg(test)]
mod tests;

pub use contract::{
    Access, CONTRACT_VERSION, Capability, ContractError, IntegrationDescriptor, IntegrationKind,
};

pub const INTEGRATIONS: &[&IntegrationDescriptor] =
    &[&panacea::DESCRIPTOR, &khmelonmix::DESCRIPTOR];

#[must_use]
pub fn integration(id: &str) -> Option<&'static IntegrationDescriptor> {
    INTEGRATIONS
        .iter()
        .copied()
        .find(|descriptor| descriptor.id == id)
}
