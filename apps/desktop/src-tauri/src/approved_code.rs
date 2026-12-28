//! Remembers the external code a person has already authorised.
//!
//! Every entry names one exact file for one game, by SHA-256. A new version of
//! a script, plugin or loader is a different entry, so it is reviewed again.
//! A missing, damaged or oversized file means that nothing is approved.
use moogle_adapter_kh1_pc::lua_backend::{LoaderState, Plugin, Script};
use moogle_domain::ContentRef;
use moogle_library::ModLibrary;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use tauri::Manager;

const SCHEMA_VERSION: u32 = 1;
const MAX_BYTES: u64 = 4 * 1024 * 1024;
const MAX_ENTRIES: usize = 10_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Kind {
    Script,
    Plugin,
    /// A loader that runs or is downloaded.
    Runtime,
    /// A loader that is put aside while the profile is active.
    Replaced,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Approval {
    kind: Kind,
    game: String,
    name: String,
    digest: String,
}

/// The mods that brought a file, by identifier, with the name people know.
/// Loaders belong to no mod.
type Mods = BTreeMap<String, String>;

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Entry {
    file: Approval,
    mods: Mods,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Stored {
    schema_version: u32,
    approvals: Vec<Entry>,
}

/// One piece of external code in the selected profile.
pub(crate) struct ExternalCode {
    approval: Approval,
    /// Identifier and name of its mod.
    origin: Option<(String, String)>,
    /// Path inside the mod, for the technical details.
    file: String,
}

/// A mod with external code, as the review shows it.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct ReviewedMod {
    pub name: String,
    /// It has code that an earlier approval did not cover. Never set in a
    /// first review, where everything is new.
    pub changed: bool,
    pub files: Vec<String>,
}

#[derive(Debug)]
pub(crate) struct Review {
    pub mods: Vec<ReviewedMod>,
    /// The loader differs from the one approved earlier.
    pub loader_changed: bool,
    /// All of it was approved before.
    pub approved: bool,
}

impl Review {
    pub(crate) fn new(code: &[ExternalCode], approved: Option<&ApprovedCode>) -> Self {
        let known = approved.map(ApprovedCode::load).unwrap_or_default();
        let is_known = |item: &ExternalCode| known.contains_key(&item.approval);
        let seen_before = code.iter().any(is_known);
        let mut order = Vec::<&str>::new();
        let mut mods = Vec::<ReviewedMod>::new();
        for item in code {
            let Some((id, name)) = &item.origin else {
                continue;
            };
            let position = order.iter().position(|known| known == id);
            let position = position.unwrap_or_else(|| {
                order.push(id);
                mods.push(ReviewedMod {
                    name: name.clone(),
                    changed: false,
                    files: Vec::new(),
                });
                mods.len() - 1
            });
            mods[position].changed |= seen_before && !is_known(item);
            mods[position].files.push(item.file.clone());
        }
        Self {
            mods,
            loader_changed: seen_before
                && code
                    .iter()
                    .any(|item| item.origin.is_none() && !is_known(item)),
            approved: !code.is_empty() && code.iter().all(is_known),
        }
    }
}

/// Everything in a profile that runs outside the manager's control.
pub(crate) fn external_code(
    game: &str,
    scripts: &[Script],
    plugins: &[Plugin],
    loader: &LoaderState,
    library: &ModLibrary,
) -> Vec<ExternalCode> {
    let approval = |kind, name: &str, digest: String| Approval {
        kind,
        game: game.to_owned(),
        name: name.to_owned(),
        digest,
    };
    let origin = |content: &ContentRef| {
        let name = library
            .packages
            .iter()
            .find(|record| record.key.mod_id == content.package)
            .map_or_else(|| content.package.to_string(), |record| record.name.clone());
        Some((content.package.to_string(), name))
    };
    let scripts = scripts.iter().map(|script| ExternalCode {
        approval: approval(
            Kind::Script,
            &script.target,
            script.content.digest.to_string(),
        ),
        origin: origin(&script.content),
        file: script.target.clone(),
    });
    let plugins = plugins.iter().map(|plugin| ExternalCode {
        approval: approval(
            Kind::Plugin,
            &plugin.destination,
            plugin.content.digest.to_string(),
        ),
        origin: origin(&plugin.content),
        file: plugin.target.clone(),
    });
    let runtime = loader.runtime_code().into_iter().map(|code| {
        let kind = if code.replaced {
            Kind::Replaced
        } else {
            Kind::Runtime
        };
        ExternalCode {
            approval: approval(kind, &code.name, code.digest),
            origin: None,
            file: code.name,
        }
    });
    scripts.chain(plugins).chain(runtime).collect()
}

/// The file that keeps the approvals, next to the library.
pub(crate) struct ApprovedCode(PathBuf);

impl ApprovedCode {
    pub(crate) fn new(path: PathBuf) -> Self {
        Self(path)
    }

    fn load(&self) -> BTreeMap<Approval, Mods> {
        read(&self.0).unwrap_or_default()
    }

    pub(crate) fn remember(&self, code: &[ExternalCode]) -> std::io::Result<()> {
        let before = self.load();
        let mut known = before.clone();
        add(&mut known, code);
        if known == before {
            return Ok(());
        }
        if known.len() > MAX_ENTRIES {
            // Starting again only costs one more review of the older profiles.
            known.clear();
            add(&mut known, code);
        }
        let folder = self
            .0
            .parent()
            .ok_or_else(|| std::io::Error::other("approvals need a folder"))?;
        std::fs::create_dir_all(folder)?;
        let mut file = tempfile::NamedTempFile::new_in(folder)?;
        serde_json::to_writer_pretty(
            &mut file,
            &Stored {
                schema_version: SCHEMA_VERSION,
                approvals: known
                    .into_iter()
                    .map(|(file, mods)| Entry { file, mods })
                    .collect(),
            },
        )?;
        file.flush()?;
        file.as_file().sync_all()?;
        file.persist(&self.0).map_err(|error| error.error)?;
        Ok(())
    }

    fn forget(&self) -> std::io::Result<()> {
        match std::fs::remove_file(&self.0) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            result => result,
        }
    }
}

fn add(known: &mut BTreeMap<Approval, Mods>, code: &[ExternalCode]) {
    for item in code {
        known
            .entry(item.approval.clone())
            .or_default()
            .extend(item.origin.clone());
    }
}

fn read(path: &Path) -> Option<BTreeMap<Approval, Mods>> {
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .ok()?
        .take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() as u64 > MAX_BYTES {
        return None;
    }
    let stored = serde_json::from_slice::<Stored>(&bytes).ok()?;
    (stored.schema_version == SCHEMA_VERSION && stored.approvals.len() <= MAX_ENTRIES).then(|| {
        stored
            .approvals
            .into_iter()
            .map(|entry| (entry.file, entry.mods))
            .collect()
    })
}

pub(crate) fn store(app: &tauri::AppHandle) -> Result<ApprovedCode, String> {
    let folder = app
        .path()
        .app_data_dir()
        .map_err(|error| error.to_string())?;
    Ok(ApprovedCode::new(folder.join("approved-code.json")))
}

/// What Settings shows: names instead of files.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct ApprovedMods {
    mods: Vec<String>,
    /// Only a loader was approved, for a profile without external code.
    #[serde(rename = "loaderOnly")]
    loader_only: bool,
}

fn approved_names(known: BTreeMap<Approval, Mods>) -> ApprovedMods {
    let loader_only = !known.is_empty();
    let mods = known.into_values().flatten().collect::<Mods>();
    let mut mods = mods.into_values().collect::<Vec<_>>();
    mods.sort_by_cached_key(|name| name.to_lowercase());
    ApprovedMods {
        loader_only: loader_only && mods.is_empty(),
        mods,
    }
}

#[tauri::command(async)]
pub fn approved_mods(app: tauri::AppHandle) -> Result<ApprovedMods, String> {
    Ok(approved_names(store(&app)?.load()))
}

#[tauri::command(async)]
pub fn forget_approved_code(app: tauri::AppHandle) -> Result<(), String> {
    // Play holds this lock until it has stored its own approval.
    let library_write = app.state::<crate::LibraryWrite>();
    let _guard = library_write.lock().map_err(|error| error.to_string())?;
    store(&app)?.forget().map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn code(game: &str, name: &str, digest: &str, origin: Option<&str>) -> ExternalCode {
        ExternalCode {
            approval: Approval {
                kind: if origin.is_some() {
                    Kind::Script
                } else {
                    Kind::Runtime
                },
                game: game.into(),
                name: name.into(),
                digest: digest.into(),
            },
            origin: origin.map(|name| (format!("id.{name}"), name.to_owned())),
            file: name.into(),
        }
    }
    fn names(store: &ApprovedCode) -> ApprovedMods {
        approved_names(store.load())
    }

    #[test]
    fn approvals_add_up_by_mod_and_can_be_forgotten() {
        let folder = tempfile::tempdir().unwrap();
        let store = ApprovedCode::new(folder.path().join("new/approved-code.json"));
        assert!(store.load().is_empty());
        store.forget().unwrap();
        store
            .remember(&[code("kh1", "LuaBackend", "9", None)])
            .unwrap();
        assert_eq!(
            names(&store),
            ApprovedMods {
                mods: vec![],
                loader_only: true
            }
        );
        store
            .remember(&[
                code("kh1", "a.lua", "1", Some("zeta")),
                code("kh1", "b.lua", "2", Some("zeta")),
                code("kh1", "c.lua", "3", Some("Alpha")),
            ])
            .unwrap();
        // The same file from another mod keeps both names.
        store
            .remember(&[code("kh1", "c.lua", "3", Some("beta"))])
            .unwrap();
        assert_eq!(
            names(&store),
            ApprovedMods {
                mods: vec!["Alpha".into(), "beta".into(), "zeta".into()],
                loader_only: false
            }
        );
        // These are the names that ApprovedCode.tsx reads.
        assert_eq!(
            serde_json::to_value(names(&store)).unwrap(),
            serde_json::json!({ "mods": ["Alpha", "beta", "zeta"], "loaderOnly": false })
        );
        store.forget().unwrap();
        assert_eq!(
            names(&store),
            ApprovedMods {
                mods: vec![],
                loader_only: false
            }
        );
    }

    #[test]
    fn a_review_names_the_mods_and_marks_only_what_changed() {
        let folder = tempfile::tempdir().unwrap();
        let store = ApprovedCode::new(folder.path().join("approved-code.json"));
        let first = [
            code("kh1", "a.lua", "1", Some("one")),
            code("kh1", "b.lua", "2", Some("one")),
            code("kh1", "loader", "9", None),
        ];
        let review = Review::new(&first, Some(&store));
        assert!(!review.approved && !review.loader_changed);
        assert_eq!(
            review.mods,
            [ReviewedMod {
                name: "one".into(),
                changed: false,
                files: vec!["a.lua".into(), "b.lua".into()]
            }]
        );
        store.remember(&first).unwrap();
        assert!(Review::new(&first, Some(&store)).approved);
        // Without the memory nothing is approved, and neither is an empty list.
        assert!(!Review::new(&first, None).approved);
        assert!(!Review::new(&[], Some(&store)).approved);

        // Another game, name or version is not the approved file.
        for other in [
            code("kh2", "a.lua", "1", Some("one")),
            code("kh1", "c.lua", "1", Some("one")),
            code("kh1", "a.lua", "3", Some("one")),
        ] {
            assert!(!Review::new(&[other], Some(&store)).approved);
        }
        let review = Review::new(
            &[
                code("kh1", "a.lua", "1", Some("one")),
                code("kh1", "z.lua", "5", Some("two")),
                code("kh1", "loader", "10", None),
            ],
            Some(&store),
        );
        assert!(!review.approved && review.loader_changed);
        let changed = review
            .mods
            .iter()
            .map(|item| (item.name.as_str(), item.changed))
            .collect::<Vec<_>>();
        assert_eq!(changed, [("one", false), ("two", true)]);
    }

    #[test]
    fn a_file_that_cannot_be_trusted_approves_nothing() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("approved-code.json");
        let store = ApprovedCode::new(path.clone());
        let items = [code("kh1", "a.lua", "1", Some("one"))];
        store.remember(&items).unwrap();
        let valid = std::fs::read_to_string(&path).unwrap();
        for text in [
            String::new(),
            valid[..valid.len() / 2].to_owned(),
            valid.replace("\"schemaVersion\": 1", "\"schemaVersion\": 2"),
            valid.replace("\"script\"", "\"anything\""),
            format!("{valid}{}", " ".repeat(MAX_BYTES as usize)),
        ] {
            assert_ne!(text, valid);
            std::fs::write(&path, text).unwrap();
            assert!(store.load().is_empty());
        }
        // The next approval repairs it.
        store.remember(&items).unwrap();
        assert!(Review::new(&items, Some(&store)).approved);
    }
}
