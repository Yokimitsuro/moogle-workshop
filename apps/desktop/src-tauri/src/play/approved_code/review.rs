//! What the player has to review before playing.

use moogle_adapter_pc::PlanParts;
use moogle_adapter_pc::lua_backend::LoaderState;
use moogle_domain::ContentRef;
use moogle_library::ModLibrary;
use serde::Serialize;

use super::store::{Approval, ApprovedCode, Kind};

/// One piece of external code in the selected profile.
pub(crate) struct ExternalCode {
    pub(super) approval: Approval,
    /// Identifier and name of its mod.
    pub(super) origin: Option<(String, String)>,
    /// Path inside the mod, for the technical details.
    pub(super) file: String,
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

/// The identifier and the name of the mod of a file.
fn origin(content: &ContentRef, library: &ModLibrary) -> Option<(String, String)> {
    let name = library
        .packages
        .iter()
        .find(|record| record.key.mod_id == content.package)
        .map_or_else(|| content.package.to_string(), |record| record.name.clone());
    Some((content.package.to_string(), name))
}

/// The libraries of mods for games that load them on their own. Each one has its path in the mod.
pub(crate) fn mod_libraries(
    game: &str,
    libraries: &[(&str, &ContentRef)],
    library: &ModLibrary,
) -> Vec<ExternalCode> {
    let code = libraries.iter().map(|(file, content)| ExternalCode {
        approval: Approval {
            kind: Kind::Module,
            game: game.to_owned(),
            name: (*file).to_owned(),
            digest: content.digest.to_string(),
        },
        origin: origin(content, library),
        file: (*file).to_owned(),
    });
    code.collect()
}

/// Everything in a profile that runs outside the manager's control.
pub(crate) fn external_code(
    game: &str,
    parts: &PlanParts,
    loader: &LoaderState,
    library: &ModLibrary,
) -> Vec<ExternalCode> {
    let approval = |kind, name: &str, digest: String| Approval {
        kind,
        game: game.to_owned(),
        name: name.to_owned(),
        digest,
    };
    let origin = |content: &ContentRef| origin(content, library);
    let scripts = parts.scripts.iter().map(|script| ExternalCode {
        approval: approval(
            Kind::Script,
            &script.target,
            script.content.digest.to_string(),
        ),
        origin: origin(&script.content),
        file: script.target.clone(),
    });
    let modules = parts.modules.iter().map(|module| ExternalCode {
        approval: approval(
            Kind::Module,
            &module.destination,
            module.content.digest.to_string(),
        ),
        origin: origin(&module.content),
        file: module.target.clone(),
    });
    let plugins = parts.plugins.iter().map(|plugin| ExternalCode {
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
    scripts
        .chain(modules)
        .chain(plugins)
        .chain(runtime)
        .collect()
}
