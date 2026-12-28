use moogle_domain::{
    ArchiveEntryAction, ArchiveEntryRecipe, ArchiveEntrySelector, ArchiveFormat, ArchiveRecipe,
    AssetPartition, AssetTarget, ContentRef, Digest, ListPatchKind, ModId, PatchAction,
    PatchOperation, VirtualPath,
};
use sha2::{Digest as _, Sha256};

pub(super) fn operation(path: &str, bytes: &[u8]) -> PatchOperation {
    let content = ContentRef {
        package: ModId::new("test.voice").unwrap(),
        path: VirtualPath::new("content/voice").unwrap(),
        size: bytes.len() as u64,
        digest: Digest::new(Sha256::digest(bytes).into()),
    };
    PatchOperation {
        source_mod: content.package.clone(),
        target: AssetTarget::Path(VirtualPath::new(path).unwrap()),
        action: PatchAction::Replace(content),
    }
}

pub(super) fn partitioned_operation(partition: &str, path: &str, bytes: &[u8]) -> PatchOperation {
    let mut operation = operation(path, bytes);
    operation.target = AssetTarget::PartitionedPath {
        partition: AssetPartition::new(partition).unwrap(),
        path: VirtualPath::new(path).unwrap(),
    };
    operation
}

pub(super) fn archive_operation(
    path: &str,
    selector: ArchiveEntrySelector,
    bytes: &[u8],
) -> PatchOperation {
    let content = ContentRef {
        package: ModId::new("test.archive").unwrap(),
        path: VirtualPath::new("content/archive-entry").unwrap(),
        size: bytes.len() as u64,
        digest: Digest::new(Sha256::digest(bytes).into()),
    };
    PatchOperation {
        source_mod: content.package.clone(),
        target: AssetTarget::Path(VirtualPath::new(path).unwrap()),
        action: PatchAction::Transform(ArchiveRecipe {
            format: ArchiveFormat::BarV1,
            entries: vec![ArchiveEntryRecipe {
                selector,
                action: ArchiveEntryAction::Replace(content),
            }],
        }),
    }
}

pub(super) fn nested_archive_operation(path: &str, bytes: &[u8]) -> PatchOperation {
    let content = ContentRef {
        package: ModId::new("test.nested-archive").unwrap(),
        path: VirtualPath::new("content/nested-entry").unwrap(),
        size: bytes.len() as u64,
        digest: Digest::new(Sha256::digest(bytes).into()),
    };
    PatchOperation {
        source_mod: content.package.clone(),
        target: AssetTarget::Path(VirtualPath::new(path).unwrap()),
        action: PatchAction::Transform(ArchiveRecipe {
            format: ArchiveFormat::BarV1,
            entries: vec![ArchiveEntryRecipe {
                selector: ArchiveEntrySelector::Position(0),
                action: ArchiveEntryAction::Transform(Box::new(ArchiveRecipe {
                    format: ArchiveFormat::BarV1,
                    entries: vec![ArchiveEntryRecipe {
                        selector: ArchiveEntrySelector::Position(1),
                        action: ArchiveEntryAction::Replace(content),
                    }],
                })),
            }],
        }),
    }
}

pub(super) fn missing_nested_motion_set_operation(path: &str, bytes: &[u8]) -> PatchOperation {
    let content = ContentRef {
        package: ModId::new("test.new-motion-set").unwrap(),
        path: VirtualPath::new("content/idle.anb").unwrap(),
        size: bytes.len() as u64,
        digest: Digest::new(Sha256::digest(bytes).into()),
    };
    PatchOperation {
        source_mod: content.package.clone(),
        target: AssetTarget::Path(VirtualPath::new(path).unwrap()),
        action: PatchAction::Transform(ArchiveRecipe {
            format: ArchiveFormat::BarV1,
            entries: vec![ArchiveEntryRecipe {
                selector: ArchiveEntrySelector::Named {
                    kind: 20,
                    name: *b"MSET",
                },
                action: ArchiveEntryAction::Transform(Box::new(ArchiveRecipe {
                    format: ArchiveFormat::BarV1Player,
                    entries: vec![ArchiveEntryRecipe {
                        selector: ArchiveEntrySelector::Named {
                            kind: 9,
                            name: *b"idle",
                        },
                        action: ArchiveEntryAction::Replace(content),
                    }],
                })),
            }],
        }),
    }
}

pub(super) fn ard_resource_patch_operation(
    package: &str,
    sources: &[(&str, &[u8])],
) -> PatchOperation {
    let package = ModId::new(package).unwrap();
    let patches = sources
        .iter()
        .map(|(path, bytes)| ContentRef {
            package: package.clone(),
            path: VirtualPath::new(*path).unwrap(),
            size: bytes.len() as u64,
            digest: Digest::new(Sha256::digest(bytes).into()),
        })
        .collect();
    PatchOperation {
        source_mod: package,
        target: AssetTarget::Path(VirtualPath::new("room0.ard").unwrap()),
        action: PatchAction::ListPatch {
            kind: ListPatchKind::Kh1ArdResource,
            patches,
        },
    }
}
