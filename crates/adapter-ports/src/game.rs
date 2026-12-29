//! The two games, and what identifies each one.

use moogle_adapter_api::Observer;
use moogle_installation_pc::validate_game_executable;
use moogle_product_catalog::{
    CODED_PORT, DAYS_MODS, DAYS_PORT, KH_PRODUCTS, KhGame, KhProduct, PortFile, game_by_id,
    is_days_mod_folder, is_port, port_file,
};
use std::path::Path;

use crate::days::WORKSPACE;
use crate::error::{Error, Result};
use crate::files::hash;

fn find(id: &str) -> Option<(&'static KhGame, &'static KhProduct)> {
    let game = game_by_id(id).filter(|game| is_port(game.id))?;
    let product = KH_PRODUCTS
        .iter()
        .find(|product| product.id == game.product_id)?;
    Some((game, product))
}

/// The edition of a game, or nothing if it is not one of these ports.
#[must_use]
pub fn edition_for_game(id: &str) -> Option<&'static str> {
    find(id).map(|(_, product)| product.edition)
}

/// The name of the program of a port.
#[must_use]
pub fn program_of(id: &str) -> Option<&'static str> {
    find(id)?.0.executable_candidates.first().copied()
}

/// The port that is in a folder, if there is one.
#[must_use]
pub fn game_at(root: &Path) -> Option<&'static str> {
    [DAYS_PORT, CODED_PORT]
        .into_iter()
        .find(|id| program_of(id).is_some_and(|program| root.join(program).is_file()))
}

/// What identifies this version of a game. Some mods only work with one.
pub fn fingerprint(id: &str, root: &Path, observer: &mut Observer<'_>) -> Result<String> {
    let (game, product) = find(id).ok_or_else(|| Error::Unsupported(id.to_owned()))?;
    let program = validate_game_executable(product.id, game.id, root).map_err(Error::Executable)?;
    if !program.starts_with(root.canonicalize()?) {
        return Err(Error::Invalid("executable escaped the installation root"));
    }
    Ok(format!("port:{}:{}", game.id, hash(&program, observer)?))
}

/// A file or a folder that this adapter can put in a game. The ones of the player are not.
#[must_use]
pub fn is_managed_install_path(path: &str) -> bool {
    let path = path.replace('\\', "/");
    if let Some((DAYS_MODS | WORKSPACE, folder)) = path.split_once('/') {
        return is_days_mod_folder(folder);
    }
    port_file(CODED_PORT, &path) == PortFile::Install
}
