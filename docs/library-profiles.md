# Local mod library and profiles

The manager keeps package discovery separate from game modification. Importing a
`.khmod` copies the package into the application library and records its validated
metadata and absolute path; it does not extract package contents or write to a
game installation.

## Schema v1

The reusable `moogle-library` crate models:

- immutable package releases identified by mod ID and semantic version;
- package dependencies, declared conflicts, and compatible variants;
- named profiles targeting a game edition;
- one selected package variant per mod in a profile;
- explicit enabled state and deterministic integer priority;
- the profile currently selected by the desktop UI.

The state has bounded collection and text sizes, rejects dangling references,
and can be validated after deserialization. Package paths must be absolute local
`.khmod` paths. The separate `moogle-library-store` crate loads at most 16 MiB
of JSON and atomically replaces valid state from a temporary file in the same
directory. The model itself performs no filesystem writes.

Priorities are ordered from lowest to highest precedence, matching patch-plan
ordering. Equal priorities are resolved deterministically by package identity
and variant ID.

When a required dependency has several matching releases, assignment uses the
highest semantic version. Build metadata carries no order, and every Git import is
`0.0.0+git.<commit>`, so equal versions are decided by the most recent import.

Game-specific compatibility remains declarative. Profiles and library records
use stable game and edition identifiers, while adapters retain responsibility
for interpreting builds, stores, assets, and installation formats.

The desktop exposes controller-friendly profile creation for the catalog
games whose mods can be installed. A profile selects one compatible variant per mod and persists its
enabled state. This milestone changes manager-owned JSON only; it does not
generate a patch plan or write to an installation.
