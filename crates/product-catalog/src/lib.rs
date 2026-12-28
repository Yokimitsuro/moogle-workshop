//! Canonical product catalog shared by store discovery and game adapters.

mod games;
pub use games::{KH_GAMES, KhGame, game_by_id};

/// One installable Kingdom Hearts PC product and its playable games.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KhProduct {
    /// Stable Moogle Workshop product identity.
    pub id: &'static str,
    /// Stable Moogle Workshop edition identity.
    pub edition: &'static str,
    /// User-facing product name.
    pub display_name: &'static str,
    /// Stable game identifiers bundled inside the product.
    pub games: &'static [&'static str],
    /// Official Steam application ID, when the product is sold there.
    pub steam_app_id: Option<&'static str>,
    /// Epic catalog namespace used in local launcher metadata.
    pub epic_namespace_id: &'static str,
    /// Official Epic Games Store page slug.
    pub epic_store_slug: &'static str,
}

const KH_1_5_2_5_GAMES: &[&str] = &[
    "kh1-final-mix",
    "kh-re-chain-of-memories",
    "kh2-final-mix",
    "kh-birth-by-sleep-final-mix",
];

const KH_2_8_GAMES: &[&str] = &["kh-dream-drop-distance-hd", "kh-0.2-birth-by-sleep"];

const KH_3_GAMES: &[&str] = &["kh3-remind"];

const KH_MOM_GAMES: &[&str] = &["kh-melody-of-memory"];

/// The installation slots of the PC manager.
///
/// Cinematic-only collection entries are intentionally not exposed as games.
pub const KH_PRODUCTS: &[KhProduct] = &[
    KhProduct {
        id: "kh-1.5-2.5",
        edition: "pc-hd-1.5-2.5",
        display_name: "KINGDOM HEARTS -HD 1.5+2.5 ReMIX-",
        games: KH_1_5_2_5_GAMES,
        steam_app_id: Some("2552430"),
        epic_namespace_id: "4158b699dd70447a981fee752d970a3e",
        epic_store_slug: "kingdom-hearts-hd-1-5-2-5-remix",
    },
    KhProduct {
        id: "kh-2.8",
        edition: "pc-hd-2.8",
        display_name: "KINGDOM HEARTS HD 2.8 Final Chapter Prologue",
        games: KH_2_8_GAMES,
        steam_app_id: Some("2552440"),
        epic_namespace_id: "c8ff067c1c984cd7ab1998e8a9afc8b6",
        epic_store_slug: "kingdom-hearts-hd-2-8-final-chapter-prologue",
    },
    KhProduct {
        id: "kh3",
        edition: "pc-kh3-remind",
        display_name: "KINGDOM HEARTS III + Re Mind",
        games: KH_3_GAMES,
        steam_app_id: Some("2552450"),
        epic_namespace_id: "0712176b5e3e49bfa8866c0ee1359f2d",
        epic_store_slug: "kingdom-hearts-iii",
    },
    KhProduct {
        id: "kh-mom",
        edition: "pc-melody-of-memory",
        display_name: "KINGDOM HEARTS Melody of Memory",
        games: KH_MOM_GAMES,
        steam_app_id: None,
        epic_namespace_id: "3671db367c594e2ab5020105dc52dc65",
        epic_store_slug: "kingdom-hearts-melody-of-memory",
    },
];

/// Finds a product by Steam app ID.
#[must_use]
pub fn product_by_steam_app_id(app_id: &str) -> Option<&'static KhProduct> {
    KH_PRODUCTS
        .iter()
        .find(|product| product.steam_app_id == Some(app_id))
}

/// Finds a product by Epic namespace ID.
#[must_use]
pub fn product_by_epic_namespace(namespace_id: &str) -> Option<&'static KhProduct> {
    KH_PRODUCTS
        .iter()
        .find(|product| product.epic_namespace_id == namespace_id)
}

/// Finds a product by its stable Moogle Workshop product ID.
#[must_use]
pub fn product_by_id(product_id: &str) -> Option<&'static KhProduct> {
    KH_PRODUCTS.iter().find(|product| product.id == product_id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use moogle_domain::{EditionId, GameId};
    use std::collections::BTreeSet;

    #[test]
    fn catalog_products_are_unique_and_portable() {
        assert_eq!(KH_PRODUCTS.len(), 4);
        let mut product_ids = BTreeSet::new();
        let mut editions = BTreeSet::new();
        let mut steam_ids = BTreeSet::new();
        let mut epic_ids = BTreeSet::new();
        let mut games = BTreeSet::new();
        for product in KH_PRODUCTS {
            assert!(product_ids.insert(product.id));
            assert!(EditionId::new(product.edition).is_ok());
            assert!(editions.insert(product.edition));
            if let Some(app) = product.steam_app_id {
                assert!(steam_ids.insert(app));
                assert!(app.bytes().all(|byte| byte.is_ascii_digit()));
                assert_eq!(product_by_steam_app_id(app), Some(product));
            }
            assert!(epic_ids.insert(product.epic_namespace_id));
            assert_eq!(product.epic_namespace_id.len(), 32);
            assert!(!product.games.is_empty());
            for game in product.games {
                assert!(games.insert(*game));
                assert!(GameId::new(*game).is_ok());
            }
        }
        assert_eq!(steam_ids.len(), 3);
    }
}
