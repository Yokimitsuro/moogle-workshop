# Core contracts

This milestone defines compile-time boundaries before any real game format is implemented.

## Domain

`moogle-domain` owns stable identifiers, host-independent virtual paths, safe installation-relative paths, immutable content references, asset targets, patch operations, plans, and cryptographic digests. Deserialization must preserve the same validation as constructors.

## Planner

`moogle-planner` accepts enabled mod intents and produces operations in deterministic precedence order. It reports cross-mod target conflicts without touching a game or silently resolving the user's choice.

## Adapter API

`moogle-adapter-api` has what the game adapters share: `ContentProvider`, which gives them the files of the mods, and the events that report their progress and can cancel the work. An adapter reads an installation, builds the new files in a temporary folder and validates them. Only the transaction layer writes to the game.

## Transaction

`moogle-transaction` owns the durable state machine, staged destinations, journal contract, installation boundary, recovery, and rollback. A production installer must persist each new state before performing the following side effect.

## Current safety boundary

The CLI exposes read-only inspection, profile-route auditing and disposable
staging commands. The desktop applies or restores supported profiles
automatically before Play through `FileInstaller`.
No verified production game adapter exists yet. See
[filesystem transactions](filesystem-transactions.md) for its validation callback,
locking, supported paths, crash guarantees and limitations.
