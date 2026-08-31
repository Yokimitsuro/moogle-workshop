# Product scope

## Goal

Replace the user-facing capabilities of the OpenKH Mod Manager with a new, independent product that supports multiple Kingdom Hearts games without requiring a full game extraction.

The first product is the Mod Manager. Editors, converters, extractors, research utilities, and other creator tools are later, optional products.

## Initial Mod Manager capabilities

- Detect supported installations and identify their edition and build.
- Import local declarative mod packages.
- Accept manually entered HTTPS sources for `.khmod`, Kingdom Hearts III
  `.pak`, arbitrary Git repositories, and KHPCPatchManager files through
  format-specific safety gates and explicit external-risk disclosure.
- Inspect metadata without extracting the complete mod or game.
- Enable, disable, order, and group mods into profiles.
- Resolve compatible dependencies and report conflicts before writing.
- Generate a deterministic patch plan.
- Rebuild only affected containers through streaming access.
- Validate staged output before installation.
- Install transactionally with backups, a durable journal, and rollback.
- Operate on Windows, Linux, and Steam Deck, including supported Proton installations.

## Deferred capabilities

- Any integrated catalog, plus a Moogle Workshop-hosted server, accounts,
  uploads, reviews, and social functionality.
- Arbitrary executable plugins. Lua game-script compatibility is now requested;
  inventory exists, while the independent execution runtime remains pending
  behind per-script consent and a validated game/build adapter (see
  [Lua runtime](lua-runtime.md)).
- Visual asset editors, converters, or a general-purpose game data explorer.
- Full-game extraction, which will exist only as an optional creator workflow.

## Meaning of "all games"

The architecture targets all relevant playable Kingdom Hearts releases, but support ships by verified adapters rather than one untestable launch. A title is supported only when its exact edition and build appear as supported in the compatibility matrix.
