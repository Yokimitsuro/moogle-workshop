# ADR 0002: Local-first operation without full extraction

Status: accepted

## Decision

The Mod Manager will operate on local packages and installed game containers without requiring a fully extracted game. It may use bounded temporary files for an individual transformation, but a persistent extracted game tree is not part of the user workflow.

**Changed later:** there is a [catalog](../external-mod-sources.md#catalog), which only reads
the public search of GitHub. Everything else still works without the internet.

Networking is optional. There is no integrated mod catalog. The application may
download a user-entered HTTPS source only after explicit activation and through
the bounded Rust quarantine. Update or source providers must never become
requirements for installing local mods.

## Consequences

Game adapters must expose read-only streams and rebuild affected containers. Extraction for creators is an optional step of [Create mods](../mod-creator.md); nothing else uses the extracted files. Disk-space estimation, staging, validation, journaling, and rollback are first-class features rather than UI conveniences.
