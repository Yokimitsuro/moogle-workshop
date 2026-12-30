# Product scope

## Goal

Provide an independent mod manager for multiple Kingdom Hearts games without requiring a full game extraction.

The first product is the Mod Manager. Editors, converters, extractors, research utilities, and other creator tools are later, optional products. The only exception is [Create mods](mod-creator.md), which extracts the files of a game if the author asks for it, and packs the ones that were changed. The programs of other authors can be installed from [Tools](tools.md).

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
- Optionally prepare KH1, Re:Chain of Memories, KH2, BBS and Dream Drop Distance Lua profiles through explicitly trusted standalone
  [LuaBackend Hook](lua-backend-integration.md), without a third-party manager dependency.
  This is experimental and not yet validated in retail gameplay.
- Optionally install and directly launch the pinned Windows build described by
  the [KHMelonMix integration](khmelonmix-integration.md). User-owned ROMs stay
  outside the collection and are never copied or uploaded.
- Operate on Windows, Linux, and Steam Deck, including supported Proton installations, and on
  a Mac with CrossOver or Heroic.

## Deferred capabilities

- A Moogle Workshop-hosted server, accounts, uploads, reviews, and social
  functionality. The [catalog](external-mod-sources.md#catalog) only lists public
  GitHub repositories.
- Arbitrary executable plugins. Lua inventory and an optional approved external
  runtime are implemented; the independent restricted execution worker still
  requires a validated game/build contract (see [Lua runtime](lua-runtime.md)).
- Visual asset editors, converters, or a general-purpose game data explorer.
- Full-game extraction to install or play mods. It only exists as an optional step to make them.

## Meaning of "all games"

The architecture targets all relevant playable Kingdom Hearts releases, but support ships by verified adapters rather than one untestable launch. See [what works in each game](compatibility-matrix.md).
