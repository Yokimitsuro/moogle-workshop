# Moogle Workshop

Moogle Workshop is an independent, local-first mod manager for the PC releases
of Kingdom Hearts. It imports community packages, keeps mods in reusable
game-scoped profiles, prepares the selected profile transactionally, and starts
the individual game from the same interface.

Moogle Workshop is a community project. It is not affiliated with or endorsed by
Square Enix or Disney.

> [!WARNING]
> Development builds are experimental. The adapters have extensive synthetic
> transaction and rollback coverage, but no PC game/build is marked supported
> until installation, launch, gameplay, switching, and restoration have been
> validated on that exact retail build. Unsupported operations stop before the
> installation is changed.

![Library, per-game profiles, and update notification](docs/screenshots/update-banner.png)

## Current capabilities

- Detect Steam, Epic, Proton, and manually selected installation roots.
- Import verified `.khmod` packages, compatible legacy ZIP and
  KHPCPatchManager archives, HTTPS Git repositories, and Unreal Engine `.pak`
  files from HTTPS or local storage. Local ZIP bundles may contain multiple
  PAK files in one mod.
- Read and translate supported `mod.yml` recipes without depending on another
  mod manager at runtime.
- Assign the same mod to multiple profiles, enable or disable profile entries,
  and set deterministic priority with four movement controls.
- Apply, reuse, switch, or restore a profile automatically when **Play** is
  selected.
- Stage changes outside the game, verify them before commit, keep recovery
  journals and backups, and roll back interrupted operations.
- Install explicitly approved Lua and DLL runtime components transactionally for
  compatible profiles.
- Navigate with mouse, keyboard, or controller while the application is focused.
- Choose one of fourteen color themes in Settings: the default and one for each
  Kingdom Hearts game, with pictures read from the installed games when possible.
- Detect the operating-system language and fall back to English. English,
  Spanish, Japanese, French, German, Italian, and Portuguese are included.
- Check for signed Moogle Workshop updates and for separately verified optional
  tool updates when their update channels are configured.

## Game adapter status

| Game | Experimental profile operations |
|---|---|
| Kingdom Hearts Final Mix | Existing PC package replacements, supported structured recipes, Lua/DLL profiles |
| Re:Chain of Memories | Existing PC package replacements, Lua/DLL profiles |
| Kingdom Hearts II Final Mix | Existing PC package replacements, supported structured recipes, Lua/DLL profiles |
| Birth by Sleep Final Mix | Existing PC package and BBS ARC operations, Lua/DLL profiles |
| Dream Drop Distance HD | Existing PC package replacements, Lua/DLL profiles |
| Birth by Sleep 0.2 | Direct opaque Unreal Engine `.pak` profiles |
| Kingdom Hearts III + Re Mind | Direct opaque Unreal Engine `.pak` profiles |

The exact recipe and platform boundaries are maintained in the
[compatibility matrix](docs/compatibility-matrix.md). A green automated test is
evidence for the implementation, not a retail-game compatibility claim.

## External source review

Community URLs are reviewed before import. The target game, source type, file
count, declared metadata, and unsupported capabilities are shown before any
package is added to the local library.

![Direct Unreal package review](docs/screenshots/external-pak-quarantine.png)

## Optional Nintendo DS integration

The Settings page can install and update the independently verified KHMelonMix
integration either inside the 1.5+2.5 collection or in a separate directory.
User-selected ROMs remain in their original folder and are only inspected
read-only. Optional assets can be installed automatically from a matching local
download or opened at their upstream download page.

![Installation settings and optional integration](docs/screenshots/integrations.png)

See the [KHMelonMix integration](docs/khmelonmix-integration.md) for its trust,
transaction, ROM, and platform boundaries.

## Architecture and safety

The Rust workspace separates product discovery, package parsing, profile
resolution, format codecs, game adapters, external tools, and filesystem
transactions. Installation code receives only allowlisted game roots and
validated plans. Imported code is never executed during inspection or planning.

The project follows an independent clean-room policy: public specifications and
observable file behavior may be studied, while third-party mod-manager source
code is not copied, translated, or reused. See the [architecture](docs/architecture.md),
[filesystem transactions](docs/filesystem-transactions.md),
[profile Play workflow](docs/profile-play-workflow.md),
[external-tool integration contract](docs/external-tool-integrations.md), and
[clean-room policy](docs/clean-room-policy.md).

## Development

The project pins Rust 1.98.0 stable, Node.js 24.20.0 LTS, and pnpm 11.24.0.

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features

# From the repository root, using the pinned Node.js toolchain:
corepack enable
corepack prepare pnpm@11.24.0 --activate
pnpm --dir apps/desktop install --frozen-lockfile
pnpm --dir apps/desktop test
pnpm --dir apps/desktop build
pnpm --dir apps/desktop build:desktop-debug
```

The last command creates a standalone debug executable with the frontend
embedded at `target/debug/moogle-workshop-desktop.exe`. It does not depend on a
running localhost development server. Use `pnpm --dir apps/desktop tauri:dev`
only for live frontend development.

Every pull request and push to `main` or `develop` runs the complete validation
matrix on Windows, Linux, and macOS. `develop` never publishes. A successful
push to `main` may create installers and a signed update manifest; see
[releases and updates](docs/release-and-updates.md).

## Documentation

- [Product scope](docs/product-scope.md)
- [Compatibility matrix](docs/compatibility-matrix.md)
- [Desktop installation](docs/desktop-installation.md)
- [External mod sources](docs/external-mod-sources.md)
- [Legacy repository compatibility](docs/legacy-repository-compat.md)
- [Lua runtime integration](docs/lua-backend-integration.md)
- [Unreal PAK adapter](docs/unreal-pak-adapter.md)
- [Controller navigation](docs/controller-navigation.md)
- [Localization](docs/localization.md)
- [Version policy](docs/version-policy.md)
