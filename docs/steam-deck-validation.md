# Steam Deck validation

Status: written and covered by tests, not yet validated on real SteamOS hardware.

## How a game starts

### Steam

Steam can only start the launcher of a collection, so the application starts the game
with the same programs that Steam uses:

1. It finds the collection in the libraries of Steam and reads
   `compatdata/<app id>/config_info`. Proton writes there which version of it the
   collection uses. Without that file, the player is asked to open the collection once
   from Steam.
2. It reads the `toolmanifest.vdf` of Proton and of the container that it needs (Steam
   Linux Runtime), and builds the command from them.
3. It gives the game access to the application cache, where the files of the profile
   are, and removes the folders of the AppImage from the variables of the system.

Steam has to be open.

Steam from Flatpak has a folder of its own, `~/.var/app/com.valvesoftware.Steam`, and sees
it as the home of the user. The application looks there for the same files, and starts the
game with `flatpak run`, in the session of the Steam that is open (`--parent-pid` and
`--parent-share-pids`). The steps are the same for the rest.

### Epic, with Heroic

Heroic installs the games of Epic on Linux. The application reads, from its folder
(`~/.config/heroic`, or the one of Flatpak):

- `legendaryConfig/legendary/installed.json` and `metadata/<game>.json`: the installed games
  and the product of each one.
- `GamesConfig/<game>.json` and `config.json`: the prefix of the game, and the Wine or Proton
  that the player chose for it.

Proton starts with umu (the one of the system, or the one that Heroic downloads), or
directly when the player turned umu off. Heroic can be closed. Without a prefix, the player
is asked to open the collection once from Heroic. Melody of Memory checks the account of the
player, so Heroic starts it.

### Common to all of them

All of this is checked before any game file changes. What Proton or Wine says of the last
game is saved in `last-game.log`, in the log folder of the application.

### KHMelonMix

Its Linux version is an AppImage, installed in a folder of its own. If the system cannot
open an AppImage directly, it is started again with `APPIMAGE_EXTRACT_AND_RUN`.

Wine uses its own copy of the system libraries unless it is told otherwise, and its
`imagehlp.dll` needs all of `dbghelp.dll`. For this reason the loaders have other names
on Linux: Panacea is `version.dll` and LuaBackend is `DINPUT8.dll`.
`WINEDLLOVERRIDES` tells Wine to use them. The configuration files contain Windows
paths, where `Z:` is the root of the disk.

## Already covered

- The desktop and Rust core build on Linux in every CI run, with the same tests as on
  Windows.
- Every push to `develop` builds an AppImage and opens it in a virtual screen. It fails
  if the interface does not appear. The AppImage does not contain `libwayland`: old
  copies of it do not work with the graphics drivers of newer systems such as SteamOS.
- The commands of Steam and Heroic, from a package and from Flatpak, were tried on Ubuntu with
  a real Proton. A small program took the place of the game: it loaded the same
  DLL files as the loaders and read a file of the application cache.
- KHMelonMix opens on Ubuntu, directly and after extracting it, and the application notices
  that it is open.
- The running programs are read from `/proc`, including the games inside Wine, so files
  do not change while a game is open.
- Steam discovery checks the native `~/.local/share/Steam`, legacy
  `~/.steam/steam`, and Flatpak Steam locations, then follows bounded
  `libraryfolders.vdf` entries for internal storage and additional libraries.
- Discovery tests exercise Linux-hosted Windows game manifests without assuming
  Windows drive letters.
- App-owned data uses platform directories and no feature requires a fully
  extracted game.
- Every app-owned action participates in keyboard and standard Gamepad API
  navigation. Pointer-only actions are not allowed.

## Required before marking Steam Deck supported

1. Install and launch the Linux release on the current stable SteamOS image.
2. Repeat launch from Desktop Mode and as a non-Steam shortcut in Game Mode.
3. Detect all three KH products installed through Proton on internal storage
   and a microSD Steam library.
4. Repeat the previous step with Steam from Flatpak and with Heroic.
5. Start each game with and without mods: files, Lua scripts and native mods. Check
   that Exit closes the loading screen and that Steam Input works.
6. Complete the primary flow with only the built-in controls, including the
   on-screen keyboard for URL entry.
7. Verify suspend/resume, offline startup, scaling at 1280×800, and clean
   uninstall.
8. Exercise bounded HTTPS quarantine for `.khmod` and KH3 `.pak` sources.
9. For each future game adapter, validate stage, launch, disable, rollback, and
   recovery after an interrupted commit.

Not supported on Linux: the PC ports, which only exist for Windows.

Until then, Linux and Steam Deck are not said to work, even when every test passes.
