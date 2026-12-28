use super::*;
use crate::panacea::files::FILES;
use std::collections::BTreeSet;

#[test]
fn destinations_are_unique_relative_files() {
    let destinations = destinations().collect::<Vec<_>>();
    assert_eq!(destinations.len(), FILES.len());
    assert_eq!(
        destinations.iter().copied().collect::<BTreeSet<_>>().len(),
        FILES.len()
    );
    assert!(destinations.iter().all(|path| {
        !path.starts_with(['/', '\\']) && !path.split(['/', '\\']).any(|part| part == "..")
    }));
}

#[test]
fn rejects_unpinned_archives_before_zip_parsing() {
    assert!(matches!(
        decode_windows_x86_64(b"not the release"),
        Err(Error::ArchiveMismatch)
    ));
}
