//! Names of the supported games and of their packages.

pub const GAME: &str = "kh1-final-mix";
pub const RECOM_GAME: &str = "kh-re-chain-of-memories";
pub const KH2_GAME: &str = "kh2-final-mix";
pub const BBS_GAME: &str = "kh-birth-by-sleep-final-mix";
pub const DDD_GAME: &str = "kh-dream-drop-distance-hd";
pub const EDITION: &str = "pc-hd-1.5-2.5";
pub const DDD_EDITION: &str = "pc-hd-2.8";
pub(crate) const PC_15_PRODUCT: &str = "kh-1.5-2.5";
pub(crate) const PC_28_PRODUCT: &str = "kh-2.8";
pub(crate) const KH1_PACKAGES: [&str; 5] = [
    "kh1_first",
    "kh1_second",
    "kh1_third",
    "kh1_fourth",
    "kh1_fifth",
];
pub(crate) const RECOM_PACKAGES: [&str; 1] = ["Recom"];
pub(crate) const KH2_PACKAGES: [&str; 6] = [
    "kh2_first",
    "kh2_second",
    "kh2_third",
    "kh2_fourth",
    "kh2_fifth",
    "kh2_sixth",
];
pub(crate) const BBS_PACKAGES: [&str; 4] = ["bbs_first", "bbs_second", "bbs_third", "bbs_fourth"];
pub(crate) const DDD_PACKAGES: [&str; 4] =
    ["kh3d_first", "kh3d_second", "kh3d_third", "kh3d_fourth"];
pub(crate) const SHARED_THEATER_PACKAGE: &str = "Theater";
// Explicit data directory, not the UI language. Never guess one from the host locale.
pub(crate) const LANGUAGES: [&str; 7] = ["dt", "en", "fr", "gr", "it", "jp", "sp"];
