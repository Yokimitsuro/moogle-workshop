# Steam Deck validation

Status: designed and covered by cross-platform tests, not yet validated on real
SteamOS hardware.

## Already covered

- The desktop and Rust core build on Linux in every CI run.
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
4. Complete the primary flow with only the built-in controls, including the
   on-screen keyboard for URL entry.
5. Verify suspend/resume, offline startup, scaling at 1280×800, and clean
   uninstall.
6. Exercise bounded HTTPS quarantine for `.khmod` and KH3 `.pak` sources.
7. For each future game adapter, validate stage, launch, disable, rollback, and
   recovery after an interrupted commit.

Until this checklist passes, the compatibility matrix remains `researching` for
Linux/Proton even when CI is green.
