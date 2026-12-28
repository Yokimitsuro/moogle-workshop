//! References to the files of a package.

use moogle_domain::{ContentRef, Digest, ModId, VirtualPath};

/// Path, size and digest of one file, as the manifest declares them.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Content<'a>(pub &'a VirtualPath, pub u64, pub Digest);

impl Content<'_> {
    pub(super) fn of(self, package: &ModId) -> ContentRef {
        let Self(path, size, digest) = self;
        ContentRef {
            package: package.clone(),
            path: path.clone(),
            size,
            digest,
        }
    }
}

pub(super) fn contents_of(contents: &[Content<'_>], package: &ModId) -> Vec<ContentRef> {
    contents.iter().map(|content| content.of(package)).collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ContentExpectation {
    pub(crate) size: u64,
    pub(crate) digest: Digest,
}
