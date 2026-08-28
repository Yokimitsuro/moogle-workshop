# Local mod library and profiles

The manager keeps package discovery separate from game modification. Importing a
`.khmod` records validated metadata and its absolute local path; it does not
extract package contents or write to a game installation.

## Schema v1

The reusable `khmm-library` crate models:

- immutable package releases identified by mod ID and semantic version;
- package dependencies, declared conflicts, and compatible variants;
- named profiles targeting a game edition;
- one selected package variant per mod in a profile;
- explicit enabled state and deterministic integer priority;
- the profile currently selected by the desktop UI.

The state has bounded collection and text sizes, rejects dangling references,
and can be validated after deserialization. Package paths must be absolute local
`.khmod` paths. A later persistence layer will store this model atomically; the
model itself performs no filesystem writes.

Priorities are ordered from lowest to highest precedence, matching patch-plan
ordering. Equal priorities are resolved deterministically by package identity
and variant ID.

Game-specific compatibility remains declarative. Profiles and library records
use stable game and edition identifiers, while adapters retain responsibility
for interpreting builds, stores, assets, and installation formats.
