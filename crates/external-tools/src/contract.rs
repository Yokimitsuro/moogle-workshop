//! How the application describes an external tool.

use std::collections::BTreeSet;
use thiserror::Error;

/// It changes when the descriptions of the tools change.
pub const CONTRACT_VERSION: u16 = 1;

/// What a tool is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum IntegrationKind {
    /// The game loads it, for a profile.
    ProfileRuntime,
    /// A separate program.
    GameBridge,
    /// A randomizer. There are none yet.
    RandomizerBridge,
}

/// What the person can do with a tool.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Capability {
    Install,
    Update,
    Launch,
    ProfileRuntime,
    OptionalAssets,
    UserSelectedContent,
    /// Not used yet.
    NetworkSession,
}

/// What a tool needs. The person must be able to know it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Access {
    WriteInstallation,
    ReadUserSelectedFiles,
    ExecuteNativeCode,
    DownloadMetadata,
    DownloadPayloads,
    /// Not used yet.
    LiveProcessMemory,
    /// Not used yet.
    RemoteSession,
}

/// A tool that the application knows.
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
    /// Checks the description. It does not download or run the tool.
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
