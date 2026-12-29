use moogle_domain::InstallPath;
use moogle_installation_pc::{
    CandidateState, PRODUCT_PROBES, ValidationError, ValidationLimits, validate_game_executable,
    validate_product_root, validate_product_root_with_limits,
};
use moogle_product_catalog::{KH_GAMES, KH_PRODUCTS};
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use tempfile::TempDir;

const PE_OFFSET: usize = 0x80;
const OPTIONAL_SIZE: usize = 0xf0;

#[test]
fn resolves_each_title_and_never_substitutes_a_collection_launcher() {
    let bytes = synthetic_pe(0x8664, 0x20b, 0x0022);
    for game in KH_GAMES {
        let temp = TempDir::new().expect("temp root");
        let probe = PRODUCT_PROBES
            .iter()
            .find(|probe| probe.product_id == game.product_id)
            .expect("product probe");
        write_marker(temp.path(), probe.executable_candidates[0], &bytes);
        // The root executable of these is already the game; the others have a launcher.
        if !["kh3", "kh-mom", "kh-days-port", "kh-coded-port"].contains(&game.product_id) {
            assert!(validate_game_executable(game.product_id, game.id, temp.path()).is_err());
        }
        let relative = game.executable_candidates[0];
        write_marker(temp.path(), relative, &bytes);
        assert_eq!(
            validate_game_executable(game.product_id, game.id, temp.path()).expect("game"),
            fs::canonicalize(temp.path().join(relative)).expect("canonical game")
        );
    }
}

#[test]
fn game_resolver_rejects_mismatched_collections_and_malformed_games() {
    assert!(validate_game_executable("kh-2.8", "kh1-final-mix", Path::new("unused")).is_err());
    assert!(validate_game_executable("kh-1.5-2.5", "kh-1.5-2.5", Path::new("unused")).is_err());
    let temp = TempDir::new().expect("temp root");
    write_marker(
        temp.path(),
        PRODUCT_PROBES[0].executable_candidates[0],
        &synthetic_pe(0x8664, 0x20b, 0x0022),
    );
    write_marker(temp.path(), "KINGDOM HEARTS FINAL MIX.exe", b"invalid");
    assert!(validate_game_executable("kh-1.5-2.5", "kh1-final-mix", temp.path()).is_err());
}

fn synthetic_pe(machine: u16, magic: u16, characteristics: u16) -> Vec<u8> {
    let mut bytes = vec![0_u8; PE_OFFSET + 24 + OPTIONAL_SIZE];
    bytes[..2].copy_from_slice(b"MZ");
    bytes[0x3c..0x40].copy_from_slice(&(PE_OFFSET as u32).to_le_bytes());
    bytes[PE_OFFSET..PE_OFFSET + 4].copy_from_slice(b"PE\0\0");
    bytes[PE_OFFSET + 4..PE_OFFSET + 6].copy_from_slice(&machine.to_le_bytes());
    bytes[PE_OFFSET + 6..PE_OFFSET + 8].copy_from_slice(&7_u16.to_le_bytes());
    bytes[PE_OFFSET + 8..PE_OFFSET + 12].copy_from_slice(&123_u32.to_le_bytes());
    bytes[PE_OFFSET + 20..PE_OFFSET + 22].copy_from_slice(&(OPTIONAL_SIZE as u16).to_le_bytes());
    bytes[PE_OFFSET + 22..PE_OFFSET + 24].copy_from_slice(&characteristics.to_le_bytes());
    bytes[PE_OFFSET + 24..PE_OFFSET + 26].copy_from_slice(&magic.to_le_bytes());
    bytes
}

fn write_marker(root: &Path, relative: &str, bytes: &[u8]) {
    let path = root.join(relative);
    fs::create_dir_all(path.parent().expect("marker parent")).expect("create marker parent");
    fs::write(path, bytes).expect("write synthetic marker");
}

#[test]
fn probes_cover_exactly_the_catalog_products_with_safe_paths() {
    assert_eq!(PRODUCT_PROBES.len(), KH_PRODUCTS.len());
    let catalog_ids = KH_PRODUCTS
        .iter()
        .map(|product| product.id)
        .collect::<BTreeSet<_>>();
    let probe_ids = PRODUCT_PROBES
        .iter()
        .map(|probe| probe.product_id)
        .collect::<BTreeSet<_>>();
    assert_eq!(probe_ids, catalog_ids);
    for probe in PRODUCT_PROBES {
        assert!(!probe.executable_candidates.is_empty());
        for candidate in probe.executable_candidates {
            assert!(InstallPath::new(candidate).is_ok());
        }
    }
}

#[test]
fn every_product_accepts_a_synthetic_amd64_collection_program() {
    let bytes = synthetic_pe(0x8664, 0x20b, 0x0022);
    for probe in PRODUCT_PROBES {
        let temp = TempDir::new().expect("temp root");
        write_marker(temp.path(), probe.executable_candidates[0], &bytes);

        let report = validate_product_root(probe.product_id, temp.path()).expect("valid root");
        assert!(report.is_valid());
        assert_eq!(
            report
                .matched()
                .expect("positive marker")
                .relative_path
                .as_path(),
            Path::new(probe.executable_candidates[0])
        );
        assert_eq!(report.positive_evidence().len(), 3);
    }
}

#[test]
fn missing_and_malformed_markers_are_reports_not_false_positives() {
    let temp = TempDir::new().expect("temp root");
    let missing = validate_product_root("kh-1.5-2.5", temp.path()).expect("valid root");
    assert!(!missing.is_valid());
    assert!(matches!(
        missing.candidates[0].state,
        CandidateState::Missing
    ));

    write_marker(
        temp.path(),
        PRODUCT_PROBES[0].executable_candidates[0],
        b"not a PE file",
    );
    let malformed = validate_product_root("kh-1.5-2.5", temp.path()).expect("valid root");
    assert!(!malformed.is_valid());
    assert!(matches!(
        malformed.candidates[0].state,
        CandidateState::Rejected(_)
    ));
}

#[test]
fn rejects_wrong_architecture_kind_program_flags_and_size() {
    let cases = [
        synthetic_pe(0x014c, 0x20b, 0x0022),
        synthetic_pe(0x8664, 0x10b, 0x0022),
        synthetic_pe(0x8664, 0x20b, 0x2022),
    ];
    for bytes in cases {
        let temp = TempDir::new().expect("temp root");
        write_marker(
            temp.path(),
            PRODUCT_PROBES[1].executable_candidates[0],
            &bytes,
        );
        let report = validate_product_root("kh-2.8", temp.path()).expect("valid root");
        assert!(!report.is_valid());
        assert!(matches!(
            report.candidates[0].state,
            CandidateState::Rejected(_)
        ));
    }

    let temp = TempDir::new().expect("temp root");
    write_marker(
        temp.path(),
        PRODUCT_PROBES[1].executable_candidates[0],
        &synthetic_pe(0x8664, 0x20b, 0x0022),
    );
    let limits = ValidationLimits {
        max_marker_bytes: 64,
        ..ValidationLimits::default()
    };
    let report =
        validate_product_root_with_limits("kh-2.8", temp.path(), &limits).expect("valid root");
    assert!(!report.is_valid());
}

#[test]
fn rejects_unknown_products_relative_roots_and_missing_roots() {
    let temp = TempDir::new().expect("temp root");
    assert!(matches!(
        validate_product_root("unknown", temp.path()),
        Err(ValidationError::UnknownProduct(_))
    ));
    assert!(matches!(
        validate_product_root("kh3", Path::new("relative")),
        Err(ValidationError::UnsafeRoot)
    ));
    assert!(matches!(
        validate_product_root("kh3", &temp.path().join("missing")),
        Err(ValidationError::MissingRoot(_))
    ));
}
