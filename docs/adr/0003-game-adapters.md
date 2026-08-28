# ADR 0003: Game and container adapters

Status: accepted

## Decision

All game-, edition-, store-, emulator-, and platform-specific behavior is implemented through adapters. The game-independent planner emits declarative operations; adapters translate those operations into validated container output.

Container families may be shared by several game adapters. Store detection, virtual asset naming, binary parsing, output building, and launching remain separable capabilities.

## Consequences

Adding a title does not require editing the domain or transaction engine. Compatibility is recorded per exact edition and build. An incomplete adapter can remain experimental without weakening guarantees for supported adapters.
