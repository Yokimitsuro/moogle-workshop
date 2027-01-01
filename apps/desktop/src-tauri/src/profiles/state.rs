use moogle_domain::ProfileId;
use moogle_library::ModLibrary;
use moogle_product_catalog::{DS_EDITION, DS_PRODUCT, KH_PRODUCTS};
use moogle_saved_games::can_have_own_saves;
use serde::Serialize;
use std::collections::BTreeMap;

use crate::system::host::display_path;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ProfileState {
    active_profile: Option<String>,
    profiles: Vec<ProfileSummary>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ProfileSummary {
    id: String,
    name: String,
    product_id: String,
    edition: String,
    game_id: Option<String>,
    /// The folder of the game that was chosen for this profile.
    installation: Option<String>,
    /// Whether it has saves for itself. `None` for the games where it is not possible.
    own_saves: Option<bool>,
    mods: Vec<ProfileModSummary>,
    /// The mods of the folder of the game that this profile turns on or off.
    folder_mods: BTreeMap<String, bool>,
    /// The place of the ones that have it, with the same numbers as the priority of `mods`.
    folder_order: BTreeMap<String, i32>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ProfileModSummary {
    id: String,
    version: String,
    name: String,
    variant_id: String,
    enabled: bool,
    priority: i32,
    options: Vec<ProfileModOptionSummary>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ProfileModOptionSummary {
    id: String,
    name: String,
    operation_count: usize,
    group: Option<String>,
    enabled: bool,
}

pub(crate) fn require_game_profile(
    library: &ModLibrary,
    profile_id: ProfileId,
) -> Result<(), String> {
    let profile = library
        .profiles
        .iter()
        .find(|profile| profile.id == profile_id)
        .ok_or_else(|| "El perfil no existe".to_owned())?;
    if profile.game.is_none() {
        return Err(
            "Este perfil antiguo es de colección. Crea un perfil para un juego concreto."
                .to_owned(),
        );
    }
    Ok(())
}

pub(crate) fn profile_state(library: &ModLibrary) -> ProfileState {
    ProfileState {
        active_profile: library.active_profile.map(|id| id.to_string()),
        profiles: library
            .profiles
            .iter()
            .map(|profile| ProfileSummary {
                id: profile.id.to_string(),
                name: profile.name.clone(),
                product_id: if profile.edition.as_str() == DS_EDITION {
                    DS_PRODUCT.to_owned()
                } else {
                    KH_PRODUCTS
                        .iter()
                        .find(|product| product.edition == profile.edition.as_str())
                        .map_or_else(|| "custom".to_owned(), |product| product.id.to_owned())
                },
                edition: profile.edition.to_string(),
                game_id: profile.game.as_ref().map(ToString::to_string),
                installation: profile.installation.as_deref().map(display_path),
                own_saves: profile
                    .game
                    .as_ref()
                    .is_some_and(|game| can_have_own_saves(game.as_str()))
                    .then_some(profile.own_saves),
                mods: profile
                    .mods
                    .iter()
                    .map(|selection| {
                        let record = library
                            .packages
                            .iter()
                            .find(|package| package.key == selection.package);
                        let name = record.map_or_else(
                            || selection.package.mod_id.to_string(),
                            |package| package.name.clone(),
                        );
                        let options = record
                            .and_then(|package| {
                                package
                                    .variants
                                    .iter()
                                    .find(|variant| variant.id == selection.variant_id)
                            })
                            .into_iter()
                            .flat_map(|variant| &variant.options)
                            .map(|option| ProfileModOptionSummary {
                                id: option.id.clone(),
                                name: option.name.clone(),
                                operation_count: option.operation_count,
                                group: option.group.clone(),
                                enabled: selection.enabled_options.contains(&option.id),
                            })
                            .collect();
                        ProfileModSummary {
                            id: selection.package.mod_id.to_string(),
                            version: selection.package.version.to_string(),
                            name,
                            variant_id: selection.variant_id.clone(),
                            enabled: selection.enabled,
                            priority: selection.priority,
                            options,
                        }
                    })
                    .collect(),
                folder_mods: profile.folder_mods.clone(),
                folder_order: profile.folder_order.clone(),
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use moogle_domain::{EditionId, GameId};

    #[test]
    fn profile_state_maps_a_catalog_edition_back_to_its_product() {
        let mut library = ModLibrary::default();
        let profile_id = library
            .create_profile(
                "Perfil de prueba",
                EditionId::new("pc-hd-2.8").expect("valid catalog edition"),
            )
            .expect("valid profile");

        let state = profile_state(&library);
        assert_eq!(state.active_profile, Some(profile_id.to_string()));
        assert_eq!(state.profiles.len(), 1);
        assert_eq!(state.profiles[0].product_id, "kh-2.8");
    }

    #[test]
    fn profile_state_preserves_the_khmelonmix_product_scope() {
        let mut library = ModLibrary::default();
        let profile_id = library
            .create_game_profile(
                "Nintendo DS profile",
                EditionId::new("khmelonmix-ds").expect("valid KHMelonMix edition"),
                GameId::new("kh-358-2-days").expect("valid Nintendo DS game id"),
            )
            .expect("valid profile");

        let state = profile_state(&library);
        assert_eq!(state.active_profile, Some(profile_id.to_string()));
        assert_eq!(state.profiles.len(), 1);
        assert_eq!(state.profiles[0].product_id, "khmelonmix");
        assert_eq!(state.profiles[0].game_id.as_deref(), Some("kh-358-2-days"));
    }
}
