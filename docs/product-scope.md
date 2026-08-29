# Product scope

## Goal

Replace the user-facing capabilities of the OpenKH Mod Manager with a new, independent product that supports multiple Kingdom Hearts games without requiring a full game extraction.

The first product is the Mod Manager. Editors, converters, extractors, research utilities, and other creator tools are later, optional products.

## Initial Mod Manager capabilities

- Detect supported installations and identify their edition and build.
- Import local declarative mod packages.
- Optionally browse the public OpenKH repository feed with explicit external
  attribution and risk disclosure.
- Accept external HTTPS source references for `.khmod`, OpenKH-compatible
  repositories, and KHPCPatchManager files through format-specific safety gates.
- Inspect metadata without extracting the complete mod or game.
- Enable, disable, order, and group mods into profiles.
- Resolve compatible dependencies and report conflicts before writing.
- Generate a deterministic patch plan.
- Rebuild only affected containers through streaming access.
- Validate staged output before installation.
- Install transactionally with backups, a durable journal, and rollback.
- Operate on Windows, Linux, and Steam Deck, including supported Proton installations.

## Deferred capabilities

- A Moogle Workshop-hosted catalog, server, accounts, uploads, reviews, and
  social functionality. The optional read-only OpenKH feed is in scope.
- Arbitrary executable plugins or scripts.
- Visual asset editors, converters, or a general-purpose game data explorer.
- Full-game extraction, which will exist only as an optional creator workflow.

## Meaning of "all games"

The architecture targets all relevant playable Kingdom Hearts releases, but support ships by verified adapters rather than one untestable launch. A title is supported only when its exact edition and build appear as supported in the compatibility matrix.
