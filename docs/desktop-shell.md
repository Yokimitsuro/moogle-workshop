# Desktop shell

The first desktop milestone is a local-first, game-read-only Tauri 2 application
for Windows, Linux, and macOS. It presents one card for each product, runs
Steam/Epic autodetection through Rust, and lets the user select an installation
directory through the native folder dialog. It can verify a local `.khmod`
package by bounded streaming or safely review and convert a local legacy ZIP
containing `mod.yml`, persist verified metadata in the application data
directory, and display it across sessions.

## Security boundary

- TypeScript receives narrow serializable DTOs; it cannot read arbitrary files.
- Steam, Epic, PE, and installation validation remain Rust-only.
- Package parsing, content verification, persistence, and resource limits remain
  Rust-only; the UI receives only a manifest summary and never extracts archive
  entries.
- Non-core Tauri capabilities are limited to the native directory picker,
  signed updater operations, and application restart after an update.
- A restrictive production CSP allows only local application assets and Tauri
  IPC. Direct external downloads remain in the validated Rust boundary.
- The development CSP additionally allows only the local Vite origin and HMR
  socket.
- Prototype freezing is enabled.
- No game write, shell execution, telemetry, or general UI network permission
  exists in this milestone. User-entered direct files may be downloaded only
  into the app-owned Rust quarantine. The updater can reach only its
  build-configured HTTPS endpoint and accepts signed artifacts only.

The UI may label a product detected, validated, or needing review. Validation is
still only collection-level evidence and does not enable the “Gestionar mods”
action until a compatible game adapter exists.

Imported packages persist atomically in the app-owned local library. The UI can
create and activate profiles for the games whose mods can be installed, assign compatible
package variants, enable or disable selections, edit their precedence, and show
the deterministic dependency-resolution report. It can explicitly verify all
enabled package payloads and display a bounded logical PatchPlan preview. The
preview is not yet bound to a validated installation; game installation remains
a separate milestone.

URL intake accepts arbitrary HTTPS Git repositories and classifies native
`.khmod`, Unreal `.pak`, and KHPCPatchManager formats. Direct legacy files enter
bounded temporary staging for `mod.yml` review; local PAK files and multi-PAK
ZIP bundles receive a game-scoped review. Native packages and generated wrappers
are fully verified before promotion to the library. Profile Play can
apply supported PC HD replacements and manager-owned PAK files through the
recoverable transaction engine. See [external mod sources](external-mod-sources.md).

All app-owned controls support spatial keyboard and standard gamepad navigation.
See [controller navigation](controller-navigation.md) for the input mapping,
focus rules, and native-dialog boundary.

## Themes

Settings offers the default theme and one for each Kingdom Hearts game. The
choice is stored in `localStorage` as `moogle-workshop.theme`; an unknown value
falls back to the default.

- `themes.ts` holds the two background colors, the accent, the decorative glow
  and the framing of the picture of each theme. Every other color is derived from
  them and set as a custom property on `<html>` before the first render.
  Stylesheets use those properties instead of literal colors.
- Library cards, profiles and game badges keep the colors and picture of their
  own game in every theme.
- Accents follow the color of each game's official logo, for example red for
  358/2 Days and yellow for Re:coded.
- `themes.test.ts` requires a contrast of at least 4.5:1 for text, accents and
  button labels, and a distinct theme for every supported game.

### Pictures

The pictures are in `src/assets/themes`, one for each theme and with its name. They
are part of the application, so it does not read the games or use the internet to show
them. They are official pictures of the games and belong to Square Enix and Disney;
the license of the code does not cover them.

To add a theme, add one entry to `themes` and one picture with the same name. A test
checks that no picture is missing. To give a game its own colors, map its identifier
in `gameThemes`.

### The picture of the player

The player can also use a picture of their own. `picture.ts` makes it smaller, at most
1920 pixels, and finds its main colors. `customTheme.ts` makes the palette: dark surfaces
of the same hue, and an accent as light as the text needs. The player can change the
accent, and show the picture in the whole window or only in the corner. In the whole
window, a light picture is covered more than a dark one, so the text is always readable.

The picture and its colors are stored in `localStorage` as `moogle-workshop.theme.custom`,
so the theme does not depend on the original file and nothing is sent anywhere.

## Frontend baseline

The frontend uses React 19.2.8, TypeScript 7.0.2, and Vite 8.2.2. Tauri core,
CLI, API, and dialog versions are fixed independently because the official
packages do not share one patch number. Node 24.20.0 is the sole LTS runtime in
this stack.

The app icon is stored as `app-icon.png`: the logo of `src/assets/logo-mw.png` on
a light tile, because the dark logo alone disappears on a dark taskbar. Desktop
PNG, ICO, ICNS, and Windows tile sizes are generated from it with `tauri icon`.

Local development keeps bundling disabled. CI enables native bundles and creates
one tested release per successful push to `main`; signed updater artifacts are
enabled only when the protected channel variables and signing key are present.
See [continuous releases and updates](release-and-updates.md).
