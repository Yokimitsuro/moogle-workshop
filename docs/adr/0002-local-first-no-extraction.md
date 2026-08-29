# ADR 0002: Local-first operation without full extraction

Status: accepted

## Decision

The Mod Manager will operate on local packages and installed game containers without requiring a fully extracted game. It may use bounded temporary files for an individual transformation, but a persistent extracted game tree is not part of the user workflow.

Networking is optional. Following an explicit product-scope expansion, Browse
may read a bounded public OpenKH metadata feed only after user activation.
Update or catalog providers must never become requirements for installing local
mods.

## Consequences

Game adapters must expose read-only streams and rebuild affected containers. Creator extraction is a separate application. Disk-space estimation, staging, validation, journaling, and rollback are first-class features rather than UI conveniences.
