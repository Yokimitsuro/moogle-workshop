//! How the program calls each game.

use moogle_adapter_pc::{BBS_GAME, DDD_GAME, KH1_GAME, KH2_GAME, RECOM_GAME};

pub struct Game {
    pub id: &'static str,
    pub name: &'static str,
    /// The game and its collection.
    pub release: &'static str,
}

pub const KH1: Game = Game {
    id: KH1_GAME,
    name: "KINGDOM HEARTS FINAL MIX",
    release: "KH1 PC 1.5+2.5",
};
pub const RECOM: Game = Game {
    id: RECOM_GAME,
    name: "Re:Chain of Memories",
    release: "Re:Chain of Memories PC 1.5+2.5",
};
pub const KH2: Game = Game {
    id: KH2_GAME,
    name: "KINGDOM HEARTS II FINAL MIX",
    release: "KH2 PC 1.5+2.5",
};
pub const BBS: Game = Game {
    id: BBS_GAME,
    name: "Birth by Sleep FINAL MIX",
    release: "Birth by Sleep PC 1.5+2.5",
};
pub const DDD: Game = Game {
    id: DDD_GAME,
    name: "Dream Drop Distance HD",
    release: "Dream Drop Distance PC 2.8",
};
