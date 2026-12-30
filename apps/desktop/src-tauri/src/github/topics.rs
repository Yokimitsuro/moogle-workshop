//! The games that a repository says with its topics.

use std::collections::BTreeSet;

/// Games whose mods cannot be added here yet.
const WITHOUT_MODS: [(&str, &str); 5] = [
    ("khmom", "kh-melody-of-memory"),
    ("khrecoded", "kh-recoded"),
    ("kh-recoded", "kh-recoded"),
    ("khml", "kh-missing-link"),
    ("missing-link", "kh-missing-link"),
];

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Games {
    pub(crate) all: BTreeSet<&'static str>,
    /// At least one of them accepts mods from this application.
    pub(crate) accept_mods: bool,
}

pub(crate) fn games_of(topics: &[String]) -> Games {
    let mut all = topics
        .iter()
        .filter_map(|topic| moogle_repository_import::known_game(topic))
        .collect::<BTreeSet<_>>();
    let accept_mods = !all.is_empty();
    all.extend(
        WITHOUT_MODS
            .iter()
            .filter(|(topic, _)| topics.iter().any(|own| own == topic))
            .map(|(_, game)| *game),
    );
    Games { all, accept_mods }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_game_can_have_several_topics() {
        for (topics, game, accepts_mods) in [
            (&["ddd", "kh3d"][..], "kh-dream-drop-distance-hd", true),
            (&["ddd"], "kh-dream-drop-distance-hd", true),
            (&["com"], "kh-re-chain-of-memories", true),
            (&["recom"], "kh-re-chain-of-memories", true),
            (&["kh02"], "kh-0.2-birth-by-sleep", true),
            (&["kh3"], "kh3-remind", true),
            (&["khmom"], "kh-melody-of-memory", false),
            (&["khdays"], "kh-358-2-days-port", true),
            (&["kh-coded"], "kh-coded", true),
            (&["kh-recoded"], "kh-recoded", false),
            (&["khml", "missing-link"], "kh-missing-link", false),
            (&["missing-link"], "kh-missing-link", false),
        ] {
            let topics: Vec<_> = topics.iter().copied().map(str::to_owned).collect();
            let games = games_of(&topics);
            assert_eq!(games.all, BTreeSet::from([game]));
            assert_eq!(games.accept_mods, accepts_mods, "{topics:?}");
        }
        assert!(games_of(&["kh2".into(), "khmom".into()]).accept_mods);
        assert_eq!(games_of(&["other".into()]), Games::default());
    }
}
