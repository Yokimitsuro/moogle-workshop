use crate::digest::Digest;
use crate::ids::{AssetPartition, GameId, InstallationId, ModId, ProfileId};
use crate::paths::{InstallPath, VirtualPath, is_portable_name};
use crate::plan::{AssetTarget, ContentRef, PatchAction, PatchOperation, PatchPlan};

#[test]
fn virtual_paths_normalize_windows_separators() {
    let path = VirtualPath::new("obj\\P_EX100.mdlx").expect("path should be valid");
    assert_eq!(path.as_str(), "obj/P_EX100.mdlx");
}

#[test]
fn virtual_paths_reject_escape_attempts() {
    for candidate in ["../secret", "a/../../secret", "/absolute", "C:\\game"] {
        assert!(VirtualPath::new(candidate).is_err(), "accepted {candidate}");
    }
}

#[test]
fn install_paths_reject_parent_components() {
    assert!(InstallPath::new("packages/../game.pkg").is_err());
    assert!(InstallPath::new("packages/game.pkg").is_ok());
}

#[test]
fn the_names_that_windows_does_not_accept_are_not_portable() {
    for good in [
        "Tool.exe",
        ".config",
        "コピー 1",
        "com10",
        "console",
        "a..b",
    ] {
        assert!(is_portable_name(good), "{good}");
    }
    for bad in [
        "", ".", "..", "a.", "a ", "a/b", "a\\b", "C:", "a:b", "a?", "a\n", "nul", "Com1.txt",
    ] {
        assert!(!is_portable_name(bad), "{bad}");
    }
}

#[test]
fn identifiers_use_a_portable_character_set() {
    assert!(GameId::new("kh2.pc").is_ok());
    assert!(GameId::new("kh2/pc").is_err());
    assert!(AssetPartition::new("kh2_fifth").is_ok());
    assert!(AssetPartition::new("../kh2_fifth").is_err());
}

#[test]
fn plan_sums_content_sizes() {
    let content = ContentRef {
        package: ModId::new("author.mod").expect("valid mod id"),
        path: VirtualPath::new("files/asset.bin").expect("valid content path"),
        size: 42,
        digest: Digest::new([0; 32]),
    };
    let operation = PatchOperation {
        source_mod: content.package.clone(),
        target: AssetTarget::Path(VirtualPath::new("target/asset.bin").expect("valid target path")),
        action: PatchAction::Replace(content),
    };

    let plan =
        PatchPlan::new(InstallationId::new(), vec![operation]).expect("plan should fit in u64");
    assert_eq!(plan.required_staging_bytes(), 42);
}

#[test]
fn digest_hex_round_trips_and_rejects_invalid_input() {
    let digest = Digest::new([0xab; 32]);
    let encoded = digest.to_hex();
    assert_eq!(encoded.parse::<Digest>().expect("valid digest"), digest);
    assert!("abc".parse::<Digest>().is_err());
    assert!(format!("{}z", &encoded[..63]).parse::<Digest>().is_err());
}

#[test]
fn uuid_identifiers_round_trip_through_text() {
    let profile = ProfileId::new();
    assert_eq!(
        profile
            .to_string()
            .parse::<ProfileId>()
            .expect("valid UUID"),
        profile
    );
}
