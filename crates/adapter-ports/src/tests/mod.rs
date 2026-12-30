//! All the games, on made-up folders.

mod days;
mod loose;
mod melody;

use moogle_adapter_api::{AdapterError, ContentProvider};
use moogle_domain::{
    AssetTarget, ContentRef, Digest, InstallationId, ModId, PatchAction, PatchOperation, PatchPlan,
    VirtualPath,
};
use sha2::{Digest as _, Sha256};
use std::cell::Cell;
use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::Path;
use std::sync::Mutex;

/// A file of a mod: identifier, path in the game and content.
type File<'a> = (&'a str, &'a str, &'a [u8]);

/// The files of some mods, and how many were read.
#[derive(Default)]
struct Content {
    files: BTreeMap<Digest, Vec<u8>>,
    read: Mutex<Cell<usize>>,
}

impl Content {
    fn reads(&self) -> usize {
        self.read.lock().unwrap().replace(0)
    }
}

impl ContentProvider for Content {
    fn copy_to(&self, content: &ContentRef, output: &mut dyn Write) -> Result<(), AdapterError> {
        let read = self.read.lock().unwrap();
        read.set(read.get() + 1);
        Ok(output.write_all(&self.files[&content.digest])?)
    }
}

/// The last file has the highest priority.
fn plan(id: InstallationId, files: &[File<'_>]) -> (PatchPlan, Content) {
    let mut content = Content::default();
    let operations = files.iter().map(|(id, target, bytes)| {
        let digest = Digest::new(Sha256::digest(bytes).into());
        content.files.insert(digest, bytes.to_vec());
        let package = ModId::new(*id).unwrap();
        PatchOperation {
            source_mod: package.clone(),
            target: AssetTarget::Path(VirtualPath::new(*target).unwrap()),
            action: PatchAction::Replace(ContentRef {
                package,
                path: VirtualPath::new("content/file.bin").unwrap(),
                size: bytes.len() as u64,
                digest,
            }),
        }
    });
    let operations = operations.collect::<Vec<_>>();
    (PatchPlan::new(id, operations).unwrap(), content)
}

fn write(root: &Path, path: &str, bytes: &[u8]) {
    let path = root.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, bytes).unwrap();
}

fn read(root: &Path, path: &str) -> String {
    let path = root.join(path);
    let bytes = fs::read(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    String::from_utf8(bytes).unwrap()
}

/// Every file of a folder, with its content.
fn snapshot(root: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut files = BTreeMap::new();
    let mut pending = vec![root.to_owned()];
    while let Some(folder) = pending.pop() {
        for entry in fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                pending.push(path);
            } else {
                let name = path.strip_prefix(root).unwrap().to_string_lossy();
                files.insert(name.replace('\\', "/"), fs::read(&path).unwrap());
            }
        }
    }
    files
}

/// A program that does nothing.
fn program() -> Vec<u8> {
    let mut bytes = vec![0; 0x188];
    bytes[..2].copy_from_slice(b"MZ");
    bytes[0x3c..0x40].copy_from_slice(&0x80_u32.to_le_bytes());
    bytes[0x80..0x84].copy_from_slice(b"PE\0\0");
    bytes[0x84..0x86].copy_from_slice(&0x8664_u16.to_le_bytes());
    bytes[0x86..0x88].copy_from_slice(&1_u16.to_le_bytes());
    bytes[0x94..0x96].copy_from_slice(&0xf0_u16.to_le_bytes());
    bytes[0x96..0x98].copy_from_slice(&0x22_u16.to_le_bytes());
    bytes[0x98..0x9a].copy_from_slice(&0x20b_u16.to_le_bytes());
    bytes
}
