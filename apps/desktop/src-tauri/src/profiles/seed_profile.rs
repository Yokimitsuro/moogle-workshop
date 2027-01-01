//! The profile of a seed of Archipelago. Each seed has its own, so they never mix.

use moogle_domain::ProfileId;
use moogle_library::{ModLibrary, ModProfile, PackageRecord};
use moogle_saved_games::can_have_own_saves;

use super::assign::assign_with_optional;
use super::default_profile::only_choice;

/// The profiles that already have the seed. Without any, creates one with the seed above the mods
/// that it needs.
pub fn prepare(
    library: &mut ModLibrary,
    record: &PackageRecord,
    name: &str,
) -> Result<Vec<ProfileId>, String> {
    let has_seed = |profile: &&ModProfile| {
        let mut mods = profile.mods.iter();
        mods.any(|selection| selection.package == record.key)
    };
    let found: Vec<_> = library.profiles.iter().filter(has_seed).collect();
    if !found.is_empty() {
        return Ok(found.iter().map(|profile| profile.id).collect());
    }
    let mut games = record.variants.iter().flat_map(|variant| &variant.games);
    let choice = match games.next() {
        Some(game) => only_choice(record, game)?,
        None => None,
    };
    let choice = choice.ok_or("This seed has no game")?;
    let mut candidate = library.clone();
    let profile = candidate
        .create_game_profile(name.trim(), choice.edition, choice.game.clone())
        .map_err(|error| error.to_string())?;
    assign_with_optional(&mut candidate, profile, record.key.clone(), choice.variant)?;
    candidate
        .set_own_saves(profile, can_have_own_saves(choice.game.as_str()))
        .map_err(|error| error.to_string())?;
    *library = candidate;
    Ok(vec![profile])
}
