//! The icon of a mod.

use super::fixture::{open_package, synthetic_rgba_png, write_legacy_zip};
use crate::archive::inspect_legacy_archive_with_progress;

#[test]
fn declared_legacy_logo_is_reviewed_and_preserved_as_package_icon() {
    let source = tempfile::tempdir().unwrap();
    let staging = tempfile::tempdir().unwrap();
    let packages = tempfile::tempdir().unwrap();
    let archive = source.path().join("legacy-logo.zip");
    let logo = synthetic_rgba_png();
    write_legacy_zip(
        &archive,
        &[
            (
                "mod.yml",
                b"title: Logo fixture\nlogo: artwork/custom.brand\ngame: kh2\nassets:\n- name: remastered/a.bin\n  method: copy\n  source:\n  - name: files/a.bin\n",
            ),
            ("artwork/custom.brand", &logo),
            ("files/a.bin", b"synthetic payload"),
        ],
    );

    let prepared =
        inspect_legacy_archive_with_progress(&archive, staging.path(), &|_, _, _| {}).unwrap();
    assert!(
        prepared
            .review()
            .icon
            .as_deref()
            .is_some_and(|icon| icon.starts_with("data:image/png;base64,"))
    );
    assert!(
        prepared
            .review()
            .warnings
            .iter()
            .all(|warning| { !warning.contains("declared logo could not be read") })
    );

    let imported = prepared.finish(packages.path(), None).unwrap();
    let package = open_package(&imported.package_path);
    let icon = package.presentation(false).unwrap().icon.unwrap();
    assert_eq!(icon.name, "media/icon.png");
    assert_eq!(icon.mime, "image/png");
    assert_eq!(icon.bytes, logo);
}
