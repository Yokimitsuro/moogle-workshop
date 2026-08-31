//! Canonical three-product catalog shared by store discovery and game adapters.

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
    /// Official Steam application ID.
    pub steam_app_id: &'static str,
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

/// The only three installation slots exposed by the initial PC manager.
///
/// Cinematic-only collection entries are intentionally not exposed as games.
pub const KH_PRODUCTS: &[KhProduct] = &[
    KhProduct {
        id: "kh-1.5-2.5",
        edition: "pc-hd-1.5-2.5",
        display_name: "KINGDOM HEARTS -HD 1.5+2.5 ReMIX-",
        games: KH_1_5_2_5_GAMES,
        steam_app_id: "2552430",
        epic_namespace_id: "4158b699dd70447a981fee752d970a3e",
        epic_store_slug: "kingdom-hearts-hd-1-5-2-5-remix",
    },
    KhProduct {
        id: "kh-2.8",
        edition: "pc-hd-2.8",
        display_name: "KINGDOM HEARTS HD 2.8 Final Chapter Prologue",
        games: KH_2_8_GAMES,
        steam_app_id: "2552440",
        epic_namespace_id: "c8ff067c1c984cd7ab1998e8a9afc8b6",
        epic_store_slug: "kingdom-hearts-hd-2-8-final-chapter-prologue",
    },
    KhProduct {
        id: "kh3",
        edition: "pc-kh3-remind",
        display_name: "KINGDOM HEARTS III + Re Mind",
        games: KH_3_GAMES,
        steam_app_id: "2552450",
        epic_namespace_id: "0712176b5e3e49bfa8866c0ee1359f2d",
        epic_store_slug: "kingdom-hearts-iii",
    },
];

/// Finds a product by Steam app ID.
#[must_use]
pub fn product_by_steam_app_id(app_id: &str) -> Option<&'static KhProduct> {
    KH_PRODUCTS
        .iter()
        .find(|product| product.steam_app_id == app_id)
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
    fn catalog_has_exactly_three_unique_portable_products() {
        assert_eq!(KH_PRODUCTS.len(), 3);
        let mut product_ids = BTreeSet::new();
        let mut editions = BTreeSet::new();
        let mut steam_ids = BTreeSet::new();
        let mut epic_ids = BTreeSet::new();
        let mut games = BTreeSet::new();
        for product in KH_PRODUCTS {
            assert!(product_ids.insert(product.id));
            assert!(EditionId::new(product.edition).is_ok());
            assert!(editions.insert(product.edition));
            assert!(steam_ids.insert(product.steam_app_id));
            assert!(
                product
                    .steam_app_id
                    .bytes()
                    .all(|byte| byte.is_ascii_digit())
            );
            assert!(epic_ids.insert(product.epic_namespace_id));
            assert_eq!(product.epic_namespace_id.len(), 32);
            assert!(!product.games.is_empty());
            for game in product.games {
                assert!(games.insert(*game));
                assert!(GameId::new(*game).is_ok());
            }
        }
    }
}
