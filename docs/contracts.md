# Core contracts

This milestone defines compile-time boundaries before any real game format is implemented.

## Domain

`moogle-domain` owns stable identifiers, host-independent virtual paths, safe installation-relative paths, immutable content references, asset targets, patch operations, plans, and cryptographic digests. Deserialization must preserve the same validation as constructors.

## Planner

`moogle-planner` accepts enabled mod intents and produces operations in deterministic precedence order. It reports cross-mod target conflicts without touching a game or silently resolving the user's choice.

## Adapter API

`moogle-adapter-api` isolates discovery and binary-format behavior. A `GameSource` exposes original assets as bounded streams. A `GameAdapter` detects installations, builds under a transaction-owned staging root, and validates staged output. It cannot install output itself.

## Transaction

`moogle-transaction` owns the durable state machine, staged destinations, journal contract, installation boundary, recovery, and rollback. A production installer must persist each new state before performing the following side effect.

## Current safety boundary

The CLI exposes read-only inspection and disposable staging commands. The
desktop exposes experimental KH1 profile application and recovery through
`FileInstaller`; it does not deploy profiles automatically on Play.
No verified production game adapter exists yet. See
[filesystem transactions](filesystem-transactions.md) for its validation callback,
locking, supported paths, crash guarantees and limitations.
