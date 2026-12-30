//! Canonical product catalog shared by store discovery and game adapters.

mod ds;
mod games;
mod mod_ini;
mod ports;
mod products;
mod text;
pub use ds::{DAYS_DS, DAYS_GAMES, DS_EDITION, DS_PRODUCT, RECODED_DS, is_ds_game};
pub use games::{KH_GAMES, KhGame, game_by_id};
pub use mod_ini::{MAX_MOD_INI_BYTES, MOD_INI, ModIni};
pub use ports::{
    CODED_FOLDERS, CODED_PORT, DAYS_MODS, DAYS_PORT, MELODY, MELODY_FILES, PortFile,
    days_mod_folder, has_loose_files, is_days_mod_folder, melody_folder, port_file,
};
pub use products::{
    KH_PRODUCTS, KhProduct, PublishedSetup, product_by_epic_namespace, product_by_id,
    product_by_steam_app_id,
};
pub use text::{clean_text, decode_text};
