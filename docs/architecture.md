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

`GameAdapter` detects compatible installations and opens a read-only `GameSource`. A `GameSource` exposes assets as bounded streams without extracting the complete game. The planner produces a `PatchPlan`; the adapter turns that plan into staged containers and validates them. The transaction layer is the only layer allowed to replace installed files.

Adapters may share container-family crates. Store and operating-system discovery are separate from binary container parsing so the same package implementation can serve Steam, Epic, Proton, and test fixtures.

## Planned repository shape

```text
crates/
  domain/
  formats-pe/
  mod-package/
  planner/
  profile-planner/
  product-catalog/
  store-epic/
  store-steam/
  transaction/
  adapter-api/
  formats/
  adapters/
apps/
  cli/
  desktop/
docs/
  adr/
  formats/
  compatibility-matrix.md
```

The desktop UI calls a narrow Rust application API. It does not receive arbitrary filesystem permissions and never implements patching behavior in TypeScript.

Optional tool adapters follow the same split: the core crate validates pinned
artifacts and bounded user inputs, the desktop application owns network and
process capabilities, and the transaction layer remains the only component
allowed to publish files inside an installation. See the
[KHMelonMix integration](khmelonmix-integration.md).

The experimental [filesystem transaction engine](filesystem-transactions.md)
now implements owned snapshots, verified backups, commit, cancellation and
restart recovery. The experimental [KH1 PC adapter](kh1-pc-adapter.md) now builds
affected HED/PKG pairs and connects its validated output to that engine. Both
are tested against temporary installations. The desktop now exposes explicit
experimental KH1 reconciliation before Play and recovery in Settings; see
[desktop installation](desktop-installation.md).
