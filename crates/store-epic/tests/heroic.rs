//! The games of Epic that Heroic installed.

use moogle_domain::{GameCommand, HostPlatform};
use moogle_product_catalog::KH_PRODUCTS;
use moogle_store_epic::{
    DiscoveryLimits, EpicDiscoveryReport, HeroicError, discover_epic, heroic_command,
    launch_address,
};
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};
use tempfile::TempDir;

const NAME: &str = "68c214c58f694ae88c2dab6f209b43e4";
const GAME: &str = "KINGDOM HEARTS II FINAL MIX.exe";

/// The first collection, installed with Heroic.
struct Deck {
    temp: TempDir,
    heroic: PathBuf,
    root: PathBuf,
}

impl Deck {
    fn new(heroic: &str) -> Self {
        let temp = tempfile::tempdir().unwrap();
        let deck = Self {
            heroic: temp.path().join(heroic),
            root: temp.path().join("Games/Heroic/KH_1.5_2.5"),
            temp,
        };
        fs::create_dir_all(&deck.root).unwrap();
        deck.write("Prefixes/KH/system.reg", "");
        deck.write("proton/proton", "");
        deck.write_heroic(
            "legendaryConfig/legendary/installed.json",
            &json!({
                NAME: { "app_name": NAME, "install_path": deck.root, "version": "1.0.0.10_WW" },
                "extra": { "install_path": deck.root, "version": "1", "is_dlc": true },
                "../outside": { "install_path": deck.root, "version": "1" },
                "other": { "install_path": "/games/other", "version": "1" },
            }),
        );
        deck.write_metadata(NAME, KH_PRODUCTS[0].epic_namespace_id.unwrap());
        deck.write_metadata("other", "another-game");
        deck.settings(json!({
            "winePrefix": deck.path("Prefixes/KH"),
            "wineVersion": { "bin": deck.path("proton/proton"), "name": "GE", "type": "proton" },
        }));
        deck
    }

    fn path(&self, path: &str) -> PathBuf {
        self.temp.path().join(path)
    }

    fn write(&self, path: &str, text: &str) {
        let path = self.path(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn write_heroic(&self, path: &str, value: &Value) {
        let path = self.heroic.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, value.to_string()).unwrap();
    }

    fn write_metadata(&self, name: &str, namespace: &str) {
        self.write_heroic(
            &format!("legendaryConfig/legendary/metadata/{name}.json"),
            &json!({ "app_name": name, "metadata": { "namespace": namespace, "id": "item" } }),
        );
    }

    fn settings(&self, settings: Value) {
        let file = format!("GamesConfig/{NAME}.json");
        self.write_heroic(&file, &json!({ NAME: settings, "version": "v0" }));
    }

    fn discover(&self) -> EpicDiscoveryReport {
        discover_epic(
            HostPlatform::Linux,
            &[],
            std::slice::from_ref(&self.heroic),
            &DiscoveryLimits::default(),
        )
    }

    fn command(&self) -> Result<GameCommand, HeroicError> {
        let cache = self.path("cache");
        heroic_command(
            &self.discover(),
            &self.root,
            &self.root.join(GAME),
            &[&cache],
        )
    }
}

fn variable(command: &GameCommand, name: &str) -> Option<PathBuf> {
    let mut variables = command.variables.iter();
    let found = variables.find(|(variable, _)| *variable == name)?;
    Some(PathBuf::from(&found.1))
}

#[test]
fn finds_the_collections_of_heroic() {
    let deck = Deck::new("config/heroic");
    let report = deck.discover();
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    assert_eq!(report.installations.len(), 1);
    let found = &report.installations[0];
    assert_eq!(found.product.id, "kh-1.5-2.5");
    assert_eq!(found.app_version, "1.0.0.10_WW");
    assert_eq!(found.root, deck.root);
    assert_eq!(
        launch_address(&report, &deck.root).unwrap(),
        format!("heroic://launch?appName={NAME}&runner=legendary")
    );

    deck.write_heroic("legendaryConfig/legendary/installed.json", &json!([]));
    let report = deck.discover();
    assert!(report.installations.is_empty());
    assert_eq!(report.warnings.len(), 1);
}

#[test]
fn a_game_starts_with_the_proton_chosen_in_heroic() {
    let deck = Deck::new("config/heroic");
    let game = deck.root.join(GAME);

    // Without the program that starts Proton outside Steam.
    let command = deck.command().unwrap();
    assert_eq!(command.program, deck.path("proton/proton"));
    assert_eq!(
        command.arguments,
        ["waitforexitandrun".into(), game.clone().into_os_string()]
    );
    let prefix = Some(deck.path("Prefixes/KH"));
    assert_eq!(variable(&command, "STEAM_COMPAT_DATA_PATH"), prefix);
    assert_eq!(variable(&command, "SteamAppId"), Some("0".into()));
    assert_eq!(command.flatpak, None);

    deck.write("config/heroic/tools/runtimes/umu/umu_run.py", "");
    let command = deck.command().unwrap();
    assert_eq!(
        command.program,
        deck.heroic.join("tools/runtimes/umu/umu_run.py")
    );
    assert_eq!(command.arguments, [game.into_os_string()]);
    assert_eq!(variable(&command, "WINEPREFIX"), prefix);
    assert_eq!(variable(&command, "PROTONPATH"), Some(deck.path("proton")));
}

#[test]
fn a_game_starts_with_wine_and_the_usual_settings() {
    let deck = Deck::new("config/heroic");
    deck.write("wine/bin/wine", "");
    deck.settings(json!({ "winePrefix": deck.path("Prefixes/KH") }));
    let program = format!("'{}'", deck.path("wine/bin/wine").display());
    let version = json!({ "bin": program, "type": "wine" });
    deck.write_heroic(
        "config.json",
        &json!({ "defaultSettings": { "wineVersion": version } }),
    );
    let command = deck.command().unwrap();
    assert_eq!(command.program, deck.path("wine/bin/wine"));
    assert_eq!(command.arguments, [deck.root.join(GAME).into_os_string()]);
}

#[test]
fn heroic_from_flatpak_starts_the_game_inside() {
    let deck = Deck::new(".var/app/com.heroicgameslauncher.hgl/config/heroic");
    let flatpak = deck.command().unwrap().flatpak.unwrap();
    assert_eq!(flatpak.application, "com.heroicgameslauncher.hgl");
    assert_eq!(flatpak.folders, [deck.root.clone(), deck.path("cache")]);
}

#[test]
fn a_collection_that_is_not_ready_is_explained() {
    let deck = Deck::new("config/heroic");
    fs::remove_dir_all(deck.path("Prefixes")).unwrap();
    assert_eq!(deck.command(), Err(HeroicError::NotPrepared));

    let deck = Deck::new("config/heroic");
    fs::remove_file(deck.path("proton/proton")).unwrap();
    assert_eq!(deck.command(), Err(HeroicError::NotPrepared));

    let deck = Deck::new("config/heroic");
    fs::remove_dir_all(deck.heroic.join("GamesConfig")).unwrap();
    assert_eq!(deck.command(), Err(HeroicError::NotPrepared));

    let deck = Deck::new("config/heroic");
    let other = heroic_command(
        &deck.discover(),
        Path::new("/games"),
        Path::new("a.exe"),
        &[],
    );
    assert_eq!(other, Err(HeroicError::NotFromHeroic));
}

#[test]
fn on_a_mac_a_game_starts_with_crossover_or_the_wine_of_apple() {
    let deck = Deck::new("config/heroic");
    let game = deck.root.join(GAME);
    let wine = deck.path("proton/proton");
    let crossover = json!({ "bin": wine, "name": "CrossOver", "type": "crossover" });
    deck.settings(json!({ "wineVersion": crossover, "wineCrossoverBottle": "KH" }));
    let command = deck.command().unwrap();
    assert_eq!(command.program, wine);
    assert_eq!(command.arguments, [game.as_os_str()]);
    assert_eq!(command.variables, [("CX_BOTTLE", "KH".into())]);

    // The bottle can be the usual one of Heroic.
    deck.settings(json!({ "wineVersion": crossover }));
    assert_eq!(deck.command(), Err(HeroicError::NotPrepared));
    let usual = json!({ "wineCrossoverBottle": "Heroic", "enableMsync": true });
    deck.write_heroic("config.json", &json!({ "defaultSettings": usual }));
    let command = deck.command().unwrap();
    assert_eq!(command.variables, [("CX_BOTTLE", "Heroic".into())]);

    deck.settings(json!({
        "winePrefix": deck.path("Prefixes/KH"),
        "wineVersion": { "bin": wine, "name": "Toolkit", "type": "toolkit" },
        "enableEsync": false,
        "advertiseAvxForRosetta": true,
    }));
    let command = deck.command().unwrap();
    assert_eq!(command.arguments, [game]);
    assert_eq!(
        variable(&command, "WINEPREFIX"),
        Some(deck.path("Prefixes/KH"))
    );
    assert_eq!(variable(&command, "WINEMSYNC"), Some("1".into()));
    assert_eq!(variable(&command, "WINEESYNC"), None);
    assert_eq!(
        variable(&command, "ROSETTA_ADVERTISE_AVX"),
        Some("1".into())
    );
}
