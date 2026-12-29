//! Says which files the game has. It helps the people who make mods.

use moogle_formats_pc_package::path_hash;
use std::cell::RefCell;
use std::collections::HashMap;

use crate::adapter::PcAdapter;
use crate::pair::bundles_for_route;
use crate::routes::split_remastered;

/// Where a file is: the package and its position there.
type Place = (usize, usize);

pub struct KnownFiles<'a> {
    adapter: &'a PcAdapter,
    /// A file can be in several packages.
    files: HashMap<[u8; 16], Vec<Place>>,
    /// The names of the HD parts of the files that were asked.
    parts: RefCell<HashMap<Place, Vec<String>>>,
}

impl PcAdapter {
    #[must_use]
    pub fn known_files(&self) -> KnownFiles<'_> {
        let mut files = HashMap::<_, Vec<_>>::new();
        for (package, pair) in self
            .pairs
            .iter()
            .enumerate()
            .filter(|(_, one)| one.implicit)
        {
            for (position, entry) in pair.index.entries().iter().enumerate() {
                files
                    .entry(entry.hash)
                    .or_default()
                    .push((package, position));
            }
        }
        KnownFiles {
            adapter: self,
            files,
            parts: RefCell::default(),
        }
    }
}

impl KnownFiles<'_> {
    /// The path with the capital letters that the game uses, or `None` when it does not have
    /// the file.
    #[must_use]
    pub fn find(&self, path: &str) -> Option<String> {
        let Some((original, part)) = split_remastered(path) else {
            return self.original(path).map(|(name, _)| name);
        };
        let (original, places) = self.original(original)?;
        let part = places.iter().find_map(|place| self.part(*place, part))?;
        Some(format!("remastered/{original}/{part}"))
    }

    fn original(&self, path: &str) -> Option<(String, &[Place])> {
        spellings(path).into_iter().find_map(|name| {
            let places = self.files.get(&path_hash(&name))?;
            Some((name, places.as_slice()))
        })
    }

    fn part(&self, place: Place, name: &str) -> Option<String> {
        let mut parts = self.parts.borrow_mut();
        let names = parts.entry(place).or_insert_with(|| self.read_parts(place));
        let mut names = names.iter();
        names.find(|part| part.eq_ignore_ascii_case(name)).cloned()
    }

    fn read_parts(&self, (package, position): Place) -> Vec<String> {
        let pair = &self.adapter.pairs[package];
        // The game has some files without contents.
        if pair.index.entries()[position].stored_size == 0 {
            return Vec::new();
        }
        bundles_for_route(&self.adapter.root, pair, position)
            .map(|bundle| bundle.sections.into_iter().map(|part| part.name).collect())
            .unwrap_or_default()
    }
}

/// The usual ways to write a name. The packages do not have the names, only a digest of each one,
/// so the capital letters matter.
fn spellings(path: &str) -> [String; 4] {
    let small = path.to_ascii_lowercase();
    let (folder, file) = small.rsplit_once('/').unwrap_or(("", &small));
    let slash = &small[folder.len()..small.len() - file.len()];
    let (name, end) = file.split_at(file.find('.').unwrap_or(file.len()));
    let big_name = format!("{folder}{slash}{}{end}", name.to_ascii_uppercase());
    [path.to_owned(), big_name, path.to_ascii_uppercase(), small]
}
