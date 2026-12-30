use super::*;
use std::fs;
use tempfile::TempDir;

const GAME: &str = "KINGDOM HEARTS II FINAL MIX.exe";

/// Steam with Proton, and the collection in another disk.
struct Deck {
    temp: TempDir,
    root: PathBuf,
}

impl Deck {
    fn new() -> Self {
        let temp = tempfile::tempdir().unwrap();
        let deck = Self {
            root: temp.path().join("card/steamapps/common/KH"),
            temp,
        };
        fs::create_dir_all(&deck.root).unwrap();
        deck.write(
            "card/steamapps/appmanifest_2552430.acf",
            &app("2552430", "KH"),
        );
        deck.write(
            "home/steam/steamapps/libraryfolders.vdf",
            &format!(
                "\"libraryfolders\"\n{{\n\"0\" {{ \"path\" {} }}\n\"1\" {{ \"path\" {} }}\n}}",
                quoted(&deck.path("home/steam")),
                quoted(&deck.path("card"))
            ),
        );
        let proton = "home/steam/steamapps/common/Proton 9.0";
        deck.write(&format!("{proton}/proton"), "");
        deck.write(
            &format!("{proton}/toolmanifest.vdf"),
            "\"manifest\" { \"version\" \"2\" \"commandline\" \"/proton %verb%\" \"require_tool_appid\" \"1628350\" }",
        );
        deck.write(
            "home/steam/steamapps/appmanifest_1628350.acf",
            &app("1628350", "SteamLinuxRuntime_sniper"),
        );
        let container = "home/steam/steamapps/common/SteamLinuxRuntime_sniper";
        deck.write(&format!("{container}/_v2-entry-point"), "");
        deck.write(
            &format!("{container}/toolmanifest.vdf"),
            "\"manifest\" { \"version\" \"2\" \"commandline\" \"/_v2-entry-point --verb=%verb% --\" }",
        );
        deck.write(
            "card/steamapps/compatdata/2552430/config_info",
            &format!(
                "9.0-203\n{0}/files/share/fonts/\n{0}/files/lib/\n{0}/files/lib64/\n{1}\n1700000000\n",
                deck.path(proton).display(),
                deck.path("home/steam").display()
            ),
        );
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

    fn command(&self) -> Result<GameCommand, ProtonError> {
        let (home, cache) = (self.path("home"), self.path("cache"));
        let game = self.root.join(GAME);
        command_in(Some(&home), &self.root, &game, &[&cache])
    }

    /// Moves Steam to the folder of Flatpak. Its files still have the old paths.
    fn with_flatpak(self) -> Self {
        let folder = self.path("home/.var/app/com.valvesoftware.Steam");
        fs::create_dir_all(&folder).unwrap();
        fs::rename(self.path("home/steam"), folder.join("steam")).unwrap();
        self
    }
}

fn quoted(path: &Path) -> String {
    format!("{:?}", path.to_str().unwrap())
}

fn app(id: &str, folder: &str) -> String {
    format!(
        "\"AppState\" {{ \"appid\" \"{id}\" \"installdir\" \"{folder}\" \"buildid\" \"1\" \"StateFlags\" \"4\" }}"
    )
}

#[test]
fn a_game_starts_like_steam_starts_it() {
    let deck = Deck::new();
    let command = deck.command().unwrap();
    let common = deck.path("home/steam/steamapps/common");
    assert_eq!(
        command.program,
        common.join("SteamLinuxRuntime_sniper/_v2-entry-point")
    );
    let arguments = command.arguments.iter().map(PathBuf::from);
    assert_eq!(
        arguments.collect::<Vec<_>>(),
        [
            PathBuf::from("--verb=waitforexitandrun"),
            PathBuf::from("--"),
            common.join("Proton 9.0/proton"),
            PathBuf::from("waitforexitandrun"),
            deck.root.join(GAME),
        ]
    );
}

#[test]
fn the_game_sees_its_disk_and_the_profile() {
    let deck = Deck::new();
    let command = deck.command().unwrap();
    let value = |name: &str| {
        let variables = command.variables.iter();
        let mut found = variables.filter(|(variable, _)| *variable == name);
        PathBuf::from(&found.next().unwrap().1)
    };
    assert_eq!(value("SteamAppId"), Path::new("2552430"));
    assert_eq!(
        value("STEAM_COMPAT_DATA_PATH"),
        deck.path("card/steamapps/compatdata/2552430")
    );
    assert_eq!(
        value("STEAM_COMPAT_CLIENT_INSTALL_PATH"),
        deck.path("home/steam")
    );
    let libraries = value("STEAM_COMPAT_LIBRARY_PATHS");
    assert_eq!(
        std::env::split_paths(&libraries).collect::<Vec<_>>(),
        [
            deck.path("card/steamapps"),
            deck.path("home/steam/steamapps")
        ]
    );
    assert_eq!(value("STEAM_COMPAT_MOUNTS"), deck.path("cache"));
}

#[test]
fn a_collection_that_steam_never_opened_is_explained() {
    let deck = Deck::new();
    fs::remove_dir_all(deck.path("card/steamapps/compatdata")).unwrap();
    assert_eq!(deck.command(), Err(ProtonError::NotPrepared));

    // The version of Proton that it used was removed.
    let deck = Deck::new();
    fs::remove_file(deck.path("home/steam/steamapps/common/Proton 9.0/proton")).unwrap();
    assert_eq!(deck.command(), Err(ProtonError::NotPrepared));

    let deck = Deck::new();
    fs::remove_file(deck.path("home/steam/steamapps/appmanifest_1628350.acf")).unwrap();
    assert_eq!(deck.command(), Err(ProtonError::NotPrepared));
}

#[test]
fn a_tool_cannot_start_a_program_outside_its_folder() {
    let deck = Deck::new();
    deck.write("home/steam/steamapps/common/evil", "");
    deck.write(
        "home/steam/steamapps/common/Proton 9.0/toolmanifest.vdf",
        "\"manifest\" { \"commandline\" \"/../evil %verb%\" }",
    );
    assert_eq!(deck.command(), Err(ProtonError::NotPrepared));
}

#[test]
fn games_from_other_places_are_rejected() {
    let temp = tempfile::tempdir().unwrap();
    let game = temp.path().join(GAME);
    assert_eq!(
        proton_command(temp.path(), &game, &[]),
        Err(ProtonError::NotFromSteam)
    );
}

#[test]
fn steam_from_flatpak_starts_the_game_inside() {
    let deck = Deck::new().with_flatpak();
    let command = deck.command().unwrap();
    let steam = deck.path("home/.var/app/com.valvesoftware.Steam/steam");
    let container = "steamapps/common/SteamLinuxRuntime_sniper/_v2-entry-point";
    assert_eq!(command.program, steam.join(container));
    let mut variables = command.variables.iter();
    let client = variables.find(|(name, _)| *name == "STEAM_COMPAT_CLIENT_INSTALL_PATH");
    assert_eq!(Path::new(&client.unwrap().1), steam);
    let flatpak = command.flatpak.unwrap();
    assert_eq!(flatpak.application, "com.valvesoftware.Steam");
    assert_eq!(flatpak.folders, [deck.path("cache")]);
}

#[test]
fn steam_from_flatpak_can_write_where_its_files_really_are() {
    let deck = Deck::new().with_flatpak();
    let info = "card/steamapps/compatdata/2552430/config_info";
    let text = fs::read_to_string(deck.path(info)).unwrap();
    let real = deck.path("home/.var/app/com.valvesoftware.Steam/steam");
    let old = deck.path("home/steam").display().to_string();
    deck.write(info, &text.replace(&old, &real.display().to_string()));
    assert!(deck.command().unwrap().flatpak.is_some());
}

#[test]
fn the_steam_that_has_the_collection_is_used() {
    // Both are installed, and only the one of Flatpak has this disk.
    let deck = Deck::new().with_flatpak();
    let real = deck.path("home/.var/app/com.valvesoftware.Steam/steam");
    copy(&real, &deck.path("home/steam"));
    deck.write(
        "home/steam/steamapps/libraryfolders.vdf",
        "\"libraryfolders\" { }",
    );
    assert!(deck.command().unwrap().flatpak.is_some());

    let deck = Deck::new();
    fs::create_dir_all(deck.path("home/.var/app/com.valvesoftware.Steam")).unwrap();
    assert_eq!(deck.command().unwrap().flatpak, None);
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap().map(Result::unwrap) {
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}
