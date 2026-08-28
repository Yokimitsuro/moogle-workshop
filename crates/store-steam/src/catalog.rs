/// One official Steam product and the playable games bundled inside it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SteamProduct {
    /// Steam application identifier.
    pub app_id: &'static str,
    /// Stable KHMM edition identifier.
    pub edition: &'static str,
    /// User-facing product name.
    pub display_name: &'static str,
    /// Stable game identifiers expected in this product.
    pub games: &'static [&'static str],
}

const KH_1_5_2_5_GAMES: &[&str] = &[
    "kh1-final-mix",
    "kh-re-chain-of-memories",
    "kh2-final-mix",
    "kh-birth-by-sleep-final-mix",
];

const KH_2_8_GAMES: &[&str] = &["kh-dream-drop-distance-hd", "kh-0.2-birth-by-sleep"];

const KH_3_GAMES: &[&str] = &["kh3-remind"];

/// Official Kingdom Hearts products currently distributed on Steam.
///
/// Cinematic-only entries are intentionally not exposed as playable games.
pub const KH_STEAM_PRODUCTS: &[SteamProduct] = &[
    SteamProduct {
        app_id: "2552430",
        edition: "pc-hd-1.5-2.5",
        display_name: "KINGDOM HEARTS -HD 1.5+2.5 ReMIX-",
        games: KH_1_5_2_5_GAMES,
    },
    SteamProduct {
        app_id: "2552440",
        edition: "pc-hd-2.8",
        display_name: "KINGDOM HEARTS HD 2.8 Final Chapter Prologue",
        games: KH_2_8_GAMES,
    },
    SteamProduct {
        app_id: "2552450",
        edition: "pc-kh3-remind",
        display_name: "KINGDOM HEARTS III + Re Mind",
        games: KH_3_GAMES,
    },
];

/// Finds a known product without accepting arbitrary application identifiers.
#[must_use]
pub fn product_by_app_id(app_id: &str) -> Option<&'static SteamProduct> {
    KH_STEAM_PRODUCTS
        .iter()
        .find(|product| product.app_id == app_id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use khmm_domain::{EditionId, GameId};
    use std::collections::BTreeSet;

    #[test]
    fn catalog_ids_and_games_are_unique() {
        let mut app_ids = BTreeSet::new();
        let mut games = BTreeSet::new();
        for product in KH_STEAM_PRODUCTS {
            assert!(app_ids.insert(product.app_id));
            assert!(product.app_id.bytes().all(|byte| byte.is_ascii_digit()));
            assert!(EditionId::new(product.edition).is_ok());
            assert!(!product.games.is_empty());
            for game in product.games {
                assert!(games.insert(*game));
                assert!(GameId::new(*game).is_ok());
            }
        }
    }
}
