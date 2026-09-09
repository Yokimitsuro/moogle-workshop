# Moogle Workshop

Moogle Workshop is an independent, cross-platform Mod Manager for supported Kingdom Hearts games. It is designed to apply mods directly to installed game containers without requiring users to extract the complete game first.

Moogle Workshop is an unofficial community project and is not affiliated with
or endorsed by Square Enix or Disney.

The current development milestone provides the desktop shell, local
library/profile flows, safe package inspection, dependency/conflict resolution,
patch-plan preview, manual intake of external Git or direct-file mod sources,
and experimental transactional PC adapters. Supported adapter operations stage,
verify, back up, apply, recover, and roll back without extracting the complete
game. Compatibility remains explicitly scoped per operation and build.

![Prominent in-app update notice](docs/screenshots/update-banner.png)

## Product boundaries

- Local-first desktop application for Windows, Linux, and Steam Deck.
- Multigame support through isolated adapters.
- Declarative mod packages, dependency resolution, conflict reporting, transactional installation, validation, backup, and rollback.
- No runtime or build dependency on third-party mod managers.
- No integrated mod catalog, server, accounts, uploads, or reviews in the
  initial product. External sources are entered manually and never required for
  local mods.
- Creator tools will be added later as optional applications that reuse the core.

See [product scope](docs/product-scope.md), [architecture](docs/architecture.md),
[desktop shell](docs/desktop-shell.md), [compatibility matrix](docs/compatibility-matrix.md),
[Steam Deck validation](docs/steam-deck-validation.md),
[release and update pipeline](docs/release-and-updates.md), and
[clean-room policy](docs/clean-room-policy.md). The optional, independently
validated Nintendo DS workflow is documented in the
[KHMelonMix integration](docs/khmelonmix-integration.md).

## Toolchains

The project pins Rust 1.98.0 stable and Node.js 24.20.0 LTS. Rust and Tauri do not have LTS release lines; their stable releases follow the maintenance policy described in [toolchain version policy](docs/version-policy.md).

## Development checks

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
cargo run -p moogle-workshop-cli -- status
cargo run -p moogle-workshop-cli -- inspect path/to/mod.khmod
cargo run -p moogle-workshop-cli -- verify path/to/mod.khmod
cargo run -p moogle-workshop-cli -- discover
cargo run -p moogle-workshop-cli -- discover-steam
cargo run -p moogle-workshop-cli -- discover-steam --root path/to/additional/Steam/library
cargo run -p moogle-workshop-cli -- validate-installation --product kh-1.5-2.5 --root path/to/game
# From apps/desktop with Node.js 24.20.0:
corepack pnpm install
pnpm test
pnpm build
pnpm tauri:dev
# To produce a directly runnable debug executable with the frontend embedded:
pnpm build:desktop-debug
```

`pnpm tauri:dev` injects the Vite development URL only for that command and
deliberately uses `target/tauri-dev`. The base Tauri configuration contains no
development URL, and the development executable cannot overwrite the standalone
`target/debug/moogle-workshop-desktop.exe`. The
`pnpm build:desktop-debug` command uses the Tauri build pipeline in debug mode,
so it embeds `apps/desktop/dist` and the standalone executable runs without
localhost.

Every pull request and push to `main` repeats these checks on Windows, Linux,
and macOS. A successful push then publishes versioned installer releases for
the supported desktop targets.
