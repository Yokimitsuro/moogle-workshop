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

A game adapter reads an installation without extracting the whole game. The planner produces a `PatchPlan`, and the adapter turns it into new containers in a temporary folder and validates them. The [transaction layer](filesystem-transactions.md) is the only one that can replace installed files.

- `domain` has the rules that every name and path must follow. Reading them from a file checks the same rules as creating them.
- `planner` puts the changes in order and says which mods change the same file. It never decides in silence that this is right.
- `adapter-api` has `ContentProvider`, which gives an adapter the files of the mods, and the events that report the progress and can cancel the work.
- `transaction` writes each step to disk before doing it, so an interrupted installation can always be undone.

There are four adapters. `adapter-pc` covers the games that keep their files in HED/PKG packages: one type, `PcAdapter`, and a table with what is different in each game. `adapter-unreal-pak` covers the games that use PAK files. `adapter-ports` covers the games whose mods are loose files: the PC ports of 358/2 Days and coded, and Melody of Memory. `adapter-ds` puts the mods in a copy of a Nintendo DS ROM and never changes the original. All of them receive the files of the mods through `ContentProvider`, from `adapter-api`.

Finding the stores is separate from reading the packages, so the same code works for Steam, Epic, Proton, Heroic, CrossOver and the tests.

## Folders

```text
crates/
  domain/              names, paths, digests and patch plans
  mod-creator/         makes a mod from the files that the player changed
  mod-package/         reads and writes .khmod files
  planner/             puts the mods of a profile in order
  profile-resolver/    dependencies and conflicts of a profile
  profile-planner/     opens the mods of a profile and makes its plan
  library/             mods and profiles; library-store/ saves them
  saved-games/         the saves that a profile has for itself
  save-editor/         reads, changes and moves the saves of the games
  repository-import/   converts mods made for other managers
  source-download/     downloads mods
  modding-tools/       the programs to make mods: tool.yml and their folder
  adapter-api/         what every game adapter needs
  adapter-pc/          games with HED/PKG packages, Panacea and LuaBackend
  adapter-unreal-pak/  games with PAK files
  adapter-ports/       PC ports of 358/2 Days and coded, and Melody of Memory
  adapter-ds/          Nintendo DS ROMs, always on a copy
  formats-*/           one crate for each file format
  extraction/          saves the extracted files, and knows which ones did not change
  transaction/         installs files, and can always undo it
  store-steam/ store-epic/ installed-ports/ product-catalog/ installation-pc/
  crossover/           the bottles of CrossOver on a Mac
  lua-runtime/ process-memory/ external-tools/ parallel/
apps/
  cli/                 one file for each group of commands
  desktop/src/         interface
    api/               the only place that calls the native side
    app/               window, navigation and start
    features/          one folder for each part of the application
    shared/            what several parts use
    controller/ i18n/ styles/ types/
  desktop/src-tauri/   native side, one folder for each part of the application
    src/system/        the computer: folders, programs and the AppImage
docs/
```

In the big crates, `lib.rs` only says what is public, and each other file does one thing. The tests are at the end of the file that they check, in `tests.rs` next to it, or in `tests/`.

The desktop UI calls a narrow Rust application API. It does not receive arbitrary filesystem permissions and never implements patching behavior in TypeScript.

The optional tools of the games follow the same rule. Their crate checks the files, the desktop
application downloads and starts them, and only the transaction layer writes in the folder
of a game. See the [KHMelonMix integration](khmelonmix-integration.md). The
[programs to make mods](tools.md) never touch a game: they only have their own folder.
