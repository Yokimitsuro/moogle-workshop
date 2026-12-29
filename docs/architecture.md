# Architecture

## Layers

1. `domain`: game-independent identifiers, virtual paths, manifests, dependency constraints, conflicts, and patch plans.
2. `mod-package`: safe streaming access to declarative mod packages.
3. `planner`: deterministic composition of enabled mods into game-independent operations.
4. `profile-planner`: reusable orchestration that resolves profiles, reopens and verifies selected packages, and supplies intents to the planner.
5. `game-adapter`: detection, version evidence, asset lookup, container building, and output validation for one format family.
6. `transaction`: staging, disk-space checks, durable journal, commit, recovery, and rollback.
7. `external-tools`: pinned artifact and user-input validation for optional,
   independently launched tools. This layer performs no download or install.
8. `application`: CLI and Tauri desktop orchestration.

Dependencies point inward. The domain and planner do not depend on a game adapter, desktop framework, store, operating system, or server.

## Core contracts

A game adapter reads an installation without extracting the whole game. The planner produces a `PatchPlan`, and the adapter turns it into new containers in a temporary folder and validates them. The transaction layer is the only one that can replace installed files.

There are four adapters. `adapter-pc` covers the games that keep their files in HED/PKG packages: one type, `PcAdapter`, and a table with what is different in each game. `adapter-unreal-pak` covers the games that use PAK files. `adapter-ports` covers the PC ports of 358/2 Days and coded, whose mods are loose files. `adapter-ds` puts the mods in a copy of a Nintendo DS ROM and never changes the original. All of them receive the files of the mods through `ContentProvider`, from `adapter-api`.

Finding the stores is separate from reading the packages, so the same code works for Steam, Epic, Proton and the tests.

## Folders

```text
crates/
  domain/              names, paths, digests and patch plans
  mod-creator/         makes a .khmod from the files that the player changed
  mod-package/         reads and writes .khmod files
  planner/             puts the mods of a profile in order
  profile-resolver/    dependencies and conflicts of a profile
  profile-planner/     opens the mods of a profile and makes its plan
  library/             mods and profiles; library-store/ saves them
  repository-import/   converts mods made for other managers
  source-download/     downloads mods
  adapter-api/         what every game adapter needs
  adapter-pc/          games with HED/PKG packages, Panacea and LuaBackend
  adapter-unreal-pak/  games with PAK files
  adapter-ports/       PC ports of 358/2 Days and coded
  adapter-ds/          Nintendo DS ROMs, always on a copy
  formats-*/           one crate for each file format
  transaction/         installs files, and can always undo it
  store-steam/ store-epic/ installed-ports/ product-catalog/ installation-pc/
  lua-runtime/ process-memory/ external-tools/ parallel/
apps/
  cli/                 one file for each group of commands
  desktop/src/         interface
    api/               calls to the native side
    app/               window, navigation and start
    features/          one folder for each part of the application
    controller/ i18n/ shared/ styles/ types/
  desktop/src-tauri/   native side, one folder for each part of the application
docs/
```

In each crate, `lib.rs` only says what is public. The tests are in `tests.rs`, next to the code that they check, or in `tests/`.

The desktop UI calls a narrow Rust application API. It does not receive arbitrary filesystem permissions and never implements patching behavior in TypeScript.

Optional tool adapters follow the same split: the core crate validates pinned
artifacts and bounded user inputs, the desktop application owns network and
process capabilities, and the transaction layer remains the only component
allowed to publish files inside an installation. See the
[KHMelonMix integration](khmelonmix-integration.md).

The experimental [filesystem transaction engine](filesystem-transactions.md)
now implements owned snapshots, verified backups, commit, cancellation and
restart recovery. The experimental [PC adapter](pc-adapter.md) now builds
affected HED/PKG pairs and connects its validated output to that engine. Both
are tested against temporary installations. The desktop now exposes explicit
experimental KH1 reconciliation before Play and recovery in Settings; see
[desktop installation](desktop-installation.md).
