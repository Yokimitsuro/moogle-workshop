# Architecture

## Layers

1. `domain`: game-independent identifiers, virtual paths, manifests, dependency constraints, conflicts, and patch plans.
2. `mod-package`: safe streaming access to declarative mod packages.
3. `planner`: deterministic composition of enabled mods into game-independent operations.
4. `profile-planner`: reusable orchestration that resolves profiles, reopens and verifies selected packages, and supplies intents to the planner.
5. `game-adapter`: detection, version evidence, asset lookup, container building, and output validation for one format family.
6. `transaction`: staging, disk-space checks, durable journal, commit, recovery, and rollback.
7. `application`: CLI and Tauri desktop orchestration.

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
