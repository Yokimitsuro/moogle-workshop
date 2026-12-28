//! The file of the game that an operation changes.

use moogle_domain::{AssetKey, AssetNamespace, AssetPartition, AssetTarget, VirtualPath};
use serde::Deserialize;

/// A target encoded either as a virtual path or an adapter-owned opaque key.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(untagged)]
pub enum TargetSpec {
    /// Named virtual game path.
    Path(PathTarget),
    /// Hashed or otherwise opaque adapter key.
    Opaque(OpaqueTarget),
}

impl TargetSpec {
    pub(super) fn to_domain(&self) -> AssetTarget {
        match self {
            Self::Path(target) => match &target.partition {
                Some(partition) => AssetTarget::PartitionedPath {
                    partition: partition.clone(),
                    path: target.path.clone(),
                },
                None => AssetTarget::Path(target.path.clone()),
            },
            Self::Opaque(target) => AssetTarget::Opaque {
                namespace: target.namespace.clone(),
                key: target.key.clone(),
            },
        }
    }
}

/// Path-based target fields.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PathTarget {
    /// Virtual path inside the game namespace.
    pub path: VirtualPath,
    /// Optional adapter-owned storage partition used to disambiguate the path.
    #[serde(default)]
    pub partition: Option<AssetPartition>,
}

/// Opaque target fields.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpaqueTarget {
    /// Adapter-owned meaning of the key.
    pub namespace: AssetNamespace,
    /// Opaque value, such as a path hash.
    pub key: AssetKey,
}
