//! The pages of the games in Nexus Mods. They open in the browser of the player.

use reqwest::Url;
use tauri_plugin_opener::OpenerExt;

use super::Result;

const MAX_TEXT: usize = 256;
/// How Nexus calls each game in its addresses. The PC version of coded has no page.
const GAMES: [(&str, &str); 10] = [
    ("kh1-final-mix", "kingdomheartsfinalmix"),
    ("kh-re-chain-of-memories", "kingdomheartsrechainofmemories"),
    ("kh2-final-mix", "kingdomhearts2finalmix"),
    (
        "kh-birth-by-sleep-final-mix",
        "kingdomheartsbirthbysleepfinalmix",
    ),
    (
        "kh-dream-drop-distance-hd",
        "kingdomheartsdreamdropdistancehd",
    ),
    (
        "kh-0.2-birth-by-sleep",
        "kingdomhearts02birthbysleepafragmentarypassage",
    ),
    ("kh3-remind", "kingdomhearts3"),
    ("kh-358-2-days", "kingdomhearts3582days"),
    ("kh-recoded", "kingdomheartsrecoded"),
    ("kh-melody-of-memory", "kingdomheartsmelodyofmemory"),
];

/// The mods of a game, or only the ones with a text in their name.
fn page(game: &str, text: &str) -> Result<Url> {
    let (_, name) = GAMES
        .iter()
        .find(|(id, _)| *id == game)
        .ok_or("Unknown game")?;
    let mut url = Url::parse(&format!("https://www.nexusmods.com/games/{name}/mods"))
        .map_err(|error| error.to_string())?;
    let text: String = text.trim().chars().take(MAX_TEXT).collect();
    if !text.is_empty() {
        url.query_pairs_mut().append_pair("keyword", &text);
    }
    Ok(url)
}

#[tauri::command]
pub async fn open_nexus_mods(app: tauri::AppHandle, game: String, text: String) -> Result<()> {
    app.opener()
        .open_url(page(&game, &text)?, None::<&str>)
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::page;

    #[test]
    fn a_search_goes_to_the_page_of_its_game() {
        let address = |text| page("kh2-final-mix", text).unwrap().to_string();
        let mods = "https://www.nexusmods.com/games/kingdomhearts2finalmix/mods";
        assert_eq!(address("  "), mods);
        assert_eq!(
            address(" sora & riku#/?x=1 "),
            format!("{mods}?keyword=sora+%26+riku%23%2F%3Fx%3D1")
        );
        for unknown in ["kh-coded", "", "../users"] {
            assert!(page(unknown, "").is_err());
        }
    }
}
