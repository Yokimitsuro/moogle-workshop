//! Playable titles, distinct from the installation products.

use crate::ports::{CODED_PORT, DAYS_PORT};

/// One game and its allowlisted executables relative to its collection root.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KhGame {
    pub id: &'static str,
    pub product_id: &'static str,
    pub display_name: &'static str,
    pub executable_candidates: &'static [&'static str],
}

/// Windows names observed in owned installations; KH3 and Melody of Memory remain experimental.
pub const KH_GAMES: &[KhGame] = &[
    KhGame {
        id: "kh1-final-mix",
        product_id: "kh-1.5-2.5",
        display_name: "KINGDOM HEARTS FINAL MIX",
        executable_candidates: &["KINGDOM HEARTS FINAL MIX.exe"],
    },
    KhGame {
        id: "kh-re-chain-of-memories",
        product_id: "kh-1.5-2.5",
        display_name: "Re:Chain of Memories",
        executable_candidates: &["KINGDOM HEARTS Re_Chain of Memories.exe"],
    },
    KhGame {
        id: "kh2-final-mix",
        product_id: "kh-1.5-2.5",
        display_name: "KINGDOM HEARTS II FINAL MIX",
        executable_candidates: &["KINGDOM HEARTS II FINAL MIX.exe"],
    },
    KhGame {
        id: "kh-birth-by-sleep-final-mix",
        product_id: "kh-1.5-2.5",
        display_name: "Birth by Sleep FINAL MIX",
        executable_candidates: &["KINGDOM HEARTS Birth by Sleep FINAL MIX.exe"],
    },
    KhGame {
        id: "kh-dream-drop-distance-hd",
        product_id: "kh-2.8",
        display_name: "Dream Drop Distance HD",
        executable_candidates: &["KINGDOM HEARTS Dream Drop Distance.exe"],
    },
    KhGame {
        id: "kh-0.2-birth-by-sleep",
        product_id: "kh-2.8",
        display_name: "Birth by Sleep 0.2",
        executable_candidates: &[
            "KINGDOM HEARTS 0.2 Birth by Sleep/Binaries/Win64/KINGDOM HEARTS 0.2 Birth by Sleep.exe",
        ],
    },
    KhGame {
        id: "kh3-remind",
        product_id: "kh3",
        display_name: "KINGDOM HEARTS III + Re Mind",
        executable_candidates: &[
            "KINGDOM HEARTS III/Binaries/Win64/KINGDOM HEARTS III.exe",
            "KINGDOM HEARTS III.exe",
        ],
    },
    KhGame {
        id: "kh-melody-of-memory",
        product_id: "kh-mom",
        display_name: "KINGDOM HEARTS Melody of Memory",
        executable_candidates: &["KINGDOM HEARTS Melody of Memory.exe"],
    },
    KhGame {
        id: DAYS_PORT,
        product_id: "kh-days-port",
        display_name: "KINGDOM HEARTS 358/2 Days (PC)",
        executable_candidates: &["khdays-native.exe"],
    },
    KhGame {
        id: CODED_PORT,
        product_id: "kh-coded-port",
        display_name: "KINGDOM HEARTS coded (PC)",
        executable_candidates: &["KH coded.exe"],
    },
];

impl KhGame {
    /// Its name for a folder. Windows does not accept some characters.
    #[must_use]
    pub fn folder_name(&self) -> String {
        self.display_name
            .replace(['<', '>', ':', '"', '/', '\\', '|', '?', '*'], " ")
    }
}

pub fn game_by_id(game_id: &str) -> Option<&'static KhGame> {
    KH_GAMES.iter().find(|game| game.id == game_id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::KH_PRODUCTS;

    #[test]
    fn folder_names_are_accepted_by_windows() {
        let name = |id| game_by_id(id).unwrap().folder_name();
        assert_eq!(name("kh-re-chain-of-memories"), "Re Chain of Memories");
        assert_eq!(name("kh2-final-mix"), "KINGDOM HEARTS II FINAL MIX");
    }

    #[test]
    fn playable_titles_exactly_cover_collection_members_without_launchers() {
        assert_eq!(KH_GAMES.len(), 10);
        for product in KH_PRODUCTS {
            for id in product.games {
                let game = game_by_id(id).expect("game in catalog");
                assert_eq!(game.product_id, product.id);
                for path in game.executable_candidates {
                    assert!(!path.to_lowercase().contains("launcher"));
                    assert!(!path.contains("ReMIX.exe"));
                    assert!(!path.contains("Final Chapter Prologue.exe"));
                }
            }
        }
        assert!(game_by_id("kh-1.5-2.5").is_none());
    }
}
