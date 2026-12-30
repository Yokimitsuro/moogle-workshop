use super::*;
use moogle_domain::EditionId;
use moogle_library::ModLibrary;
use std::fs::{self, File};

#[test]
fn missing_store_loads_an_empty_valid_library() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let store = LibraryStore::new(directory.path().join("library.json")).expect("valid path");
    let library = store.load().expect("missing store is empty");

    assert_eq!(library, ModLibrary::default());
}

#[test]
fn save_and_load_round_trip_validated_state() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let store =
        LibraryStore::new(directory.path().join("nested/library.json")).expect("valid store path");
    let mut library = ModLibrary::default();
    library
        .create_profile(
            "KH 1.5+2.5",
            EditionId::new("kh-1.5-2.5").expect("valid edition"),
        )
        .expect("valid profile");

    store.save(&library).expect("save state");
    assert_eq!(store.load().expect("load state"), library);
}

#[test]
fn relative_paths_and_malformed_state_are_rejected() {
    assert!(matches!(
        LibraryStore::new("library.json"),
        Err(StoreError::InvalidPath(_))
    ));

    let directory = tempfile::tempdir().expect("temporary directory");
    let path = directory.path().join("library.json");
    fs::write(&path, b"{ not-json").expect("write malformed fixture");
    let store = LibraryStore::new(path).expect("valid path");
    assert!(matches!(store.load(), Err(StoreError::Json(_))));
}

#[test]
fn oversized_state_is_rejected_before_parsing() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let path = directory.path().join("library.json");
    let file = File::create(&path).expect("create fixture");
    file.set_len(MAX_LIBRARY_BYTES + 1)
        .expect("extend sparse fixture");
    let store = LibraryStore::new(path).expect("valid path");

    assert!(matches!(store.load(), Err(StoreError::TooLarge)));
}
