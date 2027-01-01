# Documentation

Start with the [architecture](architecture.md) and the [scope](product-scope.md).

## The application

- [The window](desktop-shell.md): security, search, and themes
- [Controller and keyboard](controller-navigation.md)
- [Languages](localization.md)
- [Releases and updates](release-and-updates.md)
- [How to make a mod](making-mods.md), and [how Create mods works](mod-creator.md)
- [How to publish a tool](making-tools.md), and [how Tools works](tools.md)
- [Show your mods and tools](publishing.md) in the application

## Mods and profiles

- [Where mods can come from](external-mod-sources.md), with the catalog
- [How a mod is added](import-operations.md)
- [The library, its folder, and new versions](library-profiles.md)
- [Mods in several profiles](mod-profile-membership.md)
- [Order and dependencies](profile-resolution.md)
- [Playing an Archipelago seed](archipelago.md)
- [What a profile changes](plan-preview.md)
- [The `.khmod` format](khmod-format.md)
- [Compatibility with `mod.yml`](legacy-repository-compat.md)

## Playing

- [Which profile each game uses](profile-launch.md)
- [How Play prepares a profile](profile-play-workflow.md)
- [Saves for each profile](profile-saves.md)
- [The save editor](save-editor.md), and moving saves between the PC and the consoles
- [Safety while the game changes](desktop-installation.md)
- [How files are installed and restored](filesystem-transactions.md)
- [Lua scripts and DLL files](lua-backend-integration.md)
- [Linux and Steam Deck](steam-deck-validation.md)
- [Games on a Mac](mac.md)

## Games

- [What works in each game](compatibility-matrix.md)
- [Finding the games in Steam and Epic](store-discovery.md) and
  [checking their folder](installation-validation.md)
- [Games with HED/PKG packages](pc-adapter.md)
- [Games with PAK files](unreal-pak-adapter.md)
- [PC ports of 358/2 Days and coded, and Melody of Memory](ports-adapter.md)
- [Nintendo DS games with KHMelonMix](khmelonmix-integration.md)
- [Formats](formats), one page for each

## For the people who write the code

- [Contributing](../CONTRIBUTING.md): how to build it, check it and send a change
- [Decisions](adr)
- [Clean-room policy](clean-room-policy.md)
- [Versions of the tools](version-policy.md)
- [Optional external tools](external-tool-integrations.md)
- [The isolated Lua interpreter](lua-runtime.md) and its [link with the game](lua-game-bridge.md)
