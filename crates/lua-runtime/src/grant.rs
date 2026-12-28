//! What a person allows a script to do.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// One script, for one profile and one version of a game.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Binding {
    pub script_sha256: String,
    pub profile: String,
    pub game: String,
    pub build: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Permissions {
    pub memory_read: bool,
    pub memory_write: bool,
    pub discord: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Grant {
    pub binding: Binding,
    pub permissions: Permissions,
}

impl Grant {
    /// The permission is for this exact script, and not for another one.
    pub(crate) fn covers(&self, source: &[u8], binding: &Binding) -> bool {
        *binding == self.binding
            && binding.script_sha256 == format!("{:x}", Sha256::digest(source))
            && !binding.profile.is_empty()
            && !binding.game.is_empty()
            && !binding.build.is_empty()
    }
}
