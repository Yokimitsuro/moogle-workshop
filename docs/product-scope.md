# Product scope

## Goal

Provide an independent mod manager for multiple Kingdom Hearts games without requiring a full game extraction.

The first product is the Mod Manager. Editors, converters, extractors, research utilities, and other creator tools are later, optional products. The only exception is [Create mods](mod-creator.md), which extracts the files of a game if the author asks for it, and packs the ones that were changed. The programs of other authors can be installed from [Tools](tools.md).

## Initial Mod Manager capabilities

- Detect supported installations and identify their edition and build.
- Import local declarative mod packages.
- Accept manually entered HTTPS sources for `.khmod`, `.pak` of 0.2 and Kingdom Hearts III,
  `.days`, `.recoded`, arbitrary Git repositories, and KHPCPatchManager files through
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
  Panacea loads the files that a mod adds, and is downloaded only after asking.
  This is experimental: see [what has been tried](compatibility-matrix.md).
- Optionally install, update and start KHMelonMix on Windows, Linux and macOS, as described
  in the [KHMelonMix integration](khmelonmix-integration.md). The ROM of the player is never
  changed or uploaded. The mods go in a copy of it, in the folder of the application.
- Operate on Windows, Linux, and Steam Deck, including supported Proton installations, and on
  a Mac with CrossOver or Heroic.

## Deferred capabilities

- A Moogle Workshop-hosted server, accounts, uploads, reviews, and social
  functionality. The [catalog](external-mod-sources.md#catalog) only lists public
  GitHub repositories, and opens the pages of Nexus Mods in the browser.
- Plugins for the application itself. The mods with Lua scripts or DLL files do work, and
  ask first. Our own [Lua runtime](lua-runtime.md), with less permissions, is not used yet.
- Visual asset editors, converters, or a general-purpose game data explorer.
- Full-game extraction to install or play mods. It only exists as an optional step to make them.

## Meaning of "all games"

The architecture targets all relevant playable Kingdom Hearts releases, but support ships by verified adapters rather than one untestable launch. See [what works in each game](compatibility-matrix.md).
