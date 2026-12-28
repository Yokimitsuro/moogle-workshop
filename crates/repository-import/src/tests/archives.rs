//! Mods that come as a ZIP file.

use std::fs;

use super::fixture::{open_package, write_legacy_zip};
use crate::archive::inspect_legacy_archive_with_progress;
use crate::error::ImportError;

#[test]
fn reviews_and_translates_a_wrapped_legacy_zip() {
    let source = tempfile::tempdir().unwrap();
    let staging = tempfile::tempdir().unwrap();
    let packages = tempfile::tempdir().unwrap();
    let archive = source.path().join("legacy.zip");
    write_legacy_zip(
        &archive,
        &[
            (
                "portable-mod/mod.yml",
                b"title: Portable fixture\ngame: kh2\nassets:\n- name: remastered/a.bin\n  method: copy\n  source:\n  - name: files/a.bin\n",
            ),
            ("portable-mod/files/a.bin", b"synthetic payload"),
        ],
    );

    let prepared =
        inspect_legacy_archive_with_progress(&archive, staging.path(), &|_, _, _| {}).unwrap();
    assert_eq!(prepared.review().title, "Portable fixture");
    assert_eq!(
        prepared.review().detected_game.as_deref(),
        Some("kh2-final-mix")
    );
    assert_eq!(prepared.review().files, ["remastered/a.bin"]);
    let imported = prepared.finish(packages.path(), None).unwrap();
    open_package(&imported.package_path);
}

#[test]
fn rejects_unsafe_or_ambiguous_legacy_zip_layouts_without_leaving_a_checkout() {
    let source = tempfile::tempdir().unwrap();
    for (name, entries) in [
        (
            "traversal.zip",
            vec![
                ("mod.yml", b"title: Invalid\nassets: []".as_slice()),
                ("../escape.bin", b"escape".as_slice()),
            ],
        ),
        (
            "outside-wrapper.zip",
            vec![
                ("wrapper/mod.yml", b"title: Invalid\nassets: []".as_slice()),
                ("outside.bin", b"outside".as_slice()),
            ],
        ),
        (
            "collision.zip",
            vec![
                ("mod.yml", b"title: Invalid\nassets: []".as_slice()),
                ("Data.bin", b"first".as_slice()),
                ("data.bin", b"second".as_slice()),
            ],
        ),
        (
            "windows-alternate-stream.zip",
            vec![
                ("mod.yml", b"title: Invalid\nassets: []".as_slice()),
                ("files/payload.bin:stream", b"hidden".as_slice()),
            ],
        ),
        (
            "ambiguous-separator.zip",
            vec![
                ("mod.yml", b"title: Invalid\nassets: []".as_slice()),
                ("files//payload.bin", b"ambiguous".as_slice()),
            ],
        ),
    ] {
        let archive = source.path().join(name);
        write_legacy_zip(&archive, &entries);
        let staging = tempfile::tempdir().unwrap();
        assert!(
            inspect_legacy_archive_with_progress(&archive, staging.path(), &|_, _, _| {},).is_err(),
            "accepted {name}"
        );
        assert_eq!(fs::read_dir(staging.path()).unwrap().count(), 0);
    }
}

#[test]
fn rejects_a_high_ratio_legacy_zip_before_extraction() {
    let source = tempfile::tempdir().unwrap();
    let staging = tempfile::tempdir().unwrap();
    let archive = source.path().join("ratio.zip");
    let payload = vec![b'A'; 100 * 1024 * 1024];
    write_legacy_zip(
        &archive,
        &[
            ("mod.yml", b"title: Invalid\nassets: []"),
            ("payload.bin", &payload),
        ],
    );
    assert!(matches!(
        inspect_legacy_archive_with_progress(&archive, staging.path(), &|_, _, _| {}),
        Err(ImportError::TooLarge)
    ));
    assert_eq!(fs::read_dir(staging.path()).unwrap().count(), 0);
}
