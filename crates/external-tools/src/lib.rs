//! Independently validated integrations for optional external tools.
//!
//! Integrations are registered through a small, data-only contract. The
//! contract deliberately does not expose process execution or arbitrary file
//! access: desktop orchestration must still provide the allowlisted download,
//! transaction and launch implementations for every registered tool.

use std::collections::BTreeSet;
use thiserror::Error;

pub mod khmelonmix;
pub mod panacea;

/// Version of the internal integration contract understood by this build.
pub const CONTRACT_VERSION: u16 = 1;

/// How an integration participates in the game workflow.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum IntegrationKind {
    /// A profile-scoped runtime loaded by a retail game.
    ProfileRuntime,
    /// A separately launched companion or game bridge.
    GameBridge,
    /// A future seed/session bridge. Registration alone never enables it.
    RandomizerBridge,
}

/// User-visible capabilities implemented by the host for an integration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Capability {
    Install,
    Update,
    Launch,
    ProfileRuntime,
    OptionalAssets,
    UserSelectedContent,
    /// Reserved for a future explicitly consented network session adapter.
    NetworkSession,
}

/// Sensitive access that the host must disclose and constrain independently.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Access {
    WriteInstallation,
    ReadUserSelectedFiles,
    ExecuteNativeCode,
    DownloadMetadata,
    DownloadPayloads,
    /// Reserved for future process-memory randomizer adapters.
    LiveProcessMemory,
    /// Reserved for future remote multiworld sessions.
    RemoteSession,
}

/// Static metadata used to review and route a built-in integration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IntegrationDescriptor {
    pub contract_version: u16,
    pub id: &'static str,
    pub name: &'static str,
    pub version: &'static str,
    pub project_url: &'static str,
    pub releases_url: &'static str,
    pub kind: IntegrationKind,
    pub capabilities: &'static [Capability],
    pub access: &'static [Access],
    pub game_ids: &'static [&'static str],
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ContractError {
    #[error("unsupported external-tool contract version {0}")]
    Version(u16),
    #[error("invalid external-tool integration id")]
    Id,
    #[error("external-tool integration metadata is incomplete")]
    Metadata,
    #[error("external-tool integration URLs must use HTTPS")]
    Url,
    #[error("external-tool integration contains duplicate capabilities, access or games")]
    Duplicate,
    #[error("external-tool integration declares a capability without its required access")]
    MissingAccess,
}

impl IntegrationDescriptor {
    /// Validates the declarative contract only. It does not trust, download or
    /// execute the referenced tool.
    pub fn validate(&self) -> Result<(), ContractError> {
        if self.contract_version != CONTRACT_VERSION {
            return Err(ContractError::Version(self.contract_version));
        }
        if self.id.is_empty()
            || self.id.starts_with('-')
            || self.id.ends_with('-')
            || !self
                .id
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
        {
            return Err(ContractError::Id);
        }
        if self.name.trim().is_empty() || self.version.trim().is_empty() || self.game_ids.is_empty()
        {
            return Err(ContractError::Metadata);
        }
        if !is_https(self.project_url) || !is_https(self.releases_url) {
            return Err(ContractError::Url);
        }
        if has_duplicates(self.capabilities)
            || has_duplicates(self.access)
            || has_duplicates(self.game_ids)
        {
            return Err(ContractError::Duplicate);
        }
        let has = |access| self.access.contains(&access);
        for capability in self.capabilities {
            let valid = match capability {
                Capability::Install => has(Access::WriteInstallation),
                Capability::Update => {
                    has(Access::DownloadMetadata) && has(Access::DownloadPayloads)
                }
                Capability::Launch | Capability::ProfileRuntime => has(Access::ExecuteNativeCode),
                Capability::OptionalAssets => {
                    has(Access::WriteInstallation) && has(Access::DownloadPayloads)
                }
                Capability::UserSelectedContent => has(Access::ReadUserSelectedFiles),
                Capability::NetworkSession => has(Access::RemoteSession),
            };
            if !valid {
                return Err(ContractError::MissingAccess);
            }
        }
        Ok(())
    }
}

fn is_https(value: &str) -> bool {
    value.starts_with("https://") && value.len() > "https://".len()
}

fn has_duplicates<T: Ord + Copy>(values: &[T]) -> bool {
    let mut unique = BTreeSet::new();
    values.iter().copied().any(|value| !unique.insert(value))
}

/// Every built-in integration known to this build. A future randomizer must be
/// added here with an explicit descriptor and a separately reviewed host
/// implementation; data imported from a mod cannot register executable tools.
pub const INTEGRATIONS: &[&IntegrationDescriptor] =
    &[&panacea::DESCRIPTOR, &khmelonmix::DESCRIPTOR];

#[must_use]
pub fn integration(id: &str) -> Option<&'static IntegrationDescriptor> {
    INTEGRATIONS
        .iter()
        .copied()
        .find(|descriptor| descriptor.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn built_in_registry_is_unique_and_valid() {
        let mut ids = BTreeSet::new();
        for descriptor in INTEGRATIONS {
            descriptor.validate().unwrap();
            assert!(ids.insert(descriptor.id));
            assert_eq!(integration(descriptor.id), Some(*descriptor));
        }
        assert_eq!(integration("unknown"), None);
    }

    #[test]
    fn future_network_bridges_require_explicit_remote_access() {
        let invalid = IntegrationDescriptor {
            contract_version: CONTRACT_VERSION,
            id: "fixture-randomizer",
            name: "Fixture randomizer",
            version: "1",
            project_url: "https://example.invalid/project",
            releases_url: "https://example.invalid/releases",
            kind: IntegrationKind::RandomizerBridge,
            capabilities: &[Capability::NetworkSession],
            access: &[Access::LiveProcessMemory],
            game_ids: &["fixture-game"],
        };
        assert_eq!(invalid.validate(), Err(ContractError::MissingAccess));
    }

    #[test]
    fn contracts_reject_ambiguous_identity_and_duplicate_scope() {
        let invalid_identity = IntegrationDescriptor {
            contract_version: CONTRACT_VERSION,
            id: "Invalid id",
            name: "Fixture",
            version: "1",
            project_url: "https://example.invalid/project",
            releases_url: "https://example.invalid/releases",
            kind: IntegrationKind::GameBridge,
            capabilities: &[Capability::Launch],
            access: &[Access::ExecuteNativeCode],
            game_ids: &["fixture-game"],
        };
        assert_eq!(invalid_identity.validate(), Err(ContractError::Id));

        let duplicates = IntegrationDescriptor {
            id: "fixture",
            capabilities: &[Capability::Launch, Capability::Launch],
            ..invalid_identity
        };
        assert_eq!(duplicates.validate(), Err(ContractError::Duplicate));

        let insecure_url = IntegrationDescriptor {
            project_url: "http://example.invalid",
            capabilities: &[Capability::Launch],
            ..duplicates
        };
        assert_eq!(insecure_url.validate(), Err(ContractError::Url));
    }
}
