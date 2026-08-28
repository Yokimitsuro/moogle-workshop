# Desktop shell

The first desktop milestone is a local-only, game-read-only Tauri 2 application
for Windows, Linux, and macOS. It presents exactly three product cards, runs
Steam/Epic autodetection through Rust, and lets the user select an installation
directory through the native folder dialog. It can also verify a local .khmod
package by bounded streaming, persist its metadata in the application data
directory, and display it across sessions.

## Security boundary

- TypeScript receives narrow serializable DTOs; it cannot read arbitrary files.
- Steam, Epic, PE, and installation validation remain Rust-only.
- Package parsing, content verification, persistence, and resource limits remain
  Rust-only; the UI receives only a manifest summary and never extracts archive
  entries.
- The only non-core Tauri capability is opening a native directory picker.
- A restrictive production CSP allows local application assets and Tauri IPC.
- The development CSP additionally allows only the local Vite origin and HMR
  socket.
- Prototype freezing is enabled.
- No mod installation, game write, shell execution, updater, remote catalog, or
  network permission exists in this milestone.

The UI may label a product detected, validated, or needing review. Validation is
still only collection-level evidence and does not enable the “Gestionar mods”
action until a compatible game adapter exists.

Imported packages persist atomically in the app-owned local library. The UI can
create and activate profiles for each of the three products, assign compatible
package variants, enable or disable selections, edit their precedence, and show
the deterministic dependency-resolution report. It can explicitly verify all
enabled package payloads and display a bounded logical PatchPlan preview. The
preview is not yet bound to a validated installation; game installation remains
a separate milestone.

All app-owned controls support spatial keyboard and standard gamepad navigation.
See [controller navigation](controller-navigation.md) for the input mapping,
focus rules, and native-dialog boundary.

## Frontend baseline

The frontend uses React 19.2.8, TypeScript 7.0.2, and Vite 8.2.2. Tauri core,
CLI, API, and dialog versions are fixed independently because the official
packages do not share one patch number. Node 24.20.0 is the sole LTS runtime in
this stack.

The original app icon is stored as app-icon.svg. Desktop PNG, ICO, ICNS, and
Windows tile sizes are generated from it; no official game artwork is included.

Bundling remains disabled until application identifiers, signing, updater
policy, and Linux packaging targets receive their own release milestone.
