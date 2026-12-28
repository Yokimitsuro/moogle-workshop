use super::*;
use crate::archive::{Limits, Selection, read_files};
use crate::contract::{ContractError, IntegrationKind};
use std::collections::BTreeSet;
use std::io::{Cursor, Write};
use zip::write::SimpleFileOptions;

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

fn zip(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, bytes) in files {
        writer
            .start_file(*name, SimpleFileOptions::default())
            .unwrap();
        writer.write_all(bytes).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

#[test]
fn selected_files_must_be_complete_and_the_others_are_ignored() {
    const LIMITS: Limits = Limits {
        entries: 3,
        file_bytes: 4,
        total_bytes: 5,
    };
    let archive = zip(&[
        ("a.dll", b"one"),
        ("b.dll", b"no"),
        ("readme.txt", b"long text"),
    ]);
    let read = |files: &[(&'static str, u64)]| {
        let sizes = files.iter().copied().collect();
        read_files(&archive, &LIMITS, &Selection::Some(&sizes))
    };
    let files = read(&[("a.dll", 3), ("b.dll", 2)]).unwrap();
    assert_eq!(files.len(), 2);
    assert_eq!(files["a.dll"], b"one");

    assert!(read(&[("a.dll", 3), ("missing.dll", 1)]).is_err());
    assert!(read(&[("a.dll", 2)]).is_err());
    assert!(read(&[("readme.txt", 9)]).is_err());
    let small = Limits {
        total_bytes: 4,
        ..LIMITS
    };
    let sizes = [("a.dll", 3), ("b.dll", 2)].into();
    assert!(read_files(&archive, &small, &Selection::Some(&sizes)).is_err());
    let few = Limits {
        entries: 2,
        ..LIMITS
    };
    assert!(read_files(&archive, &few, &Selection::Some(&sizes)).is_err());
}
