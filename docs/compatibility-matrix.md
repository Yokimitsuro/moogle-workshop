# What works in each game

Everything is still experimental: the tests cover it with invented files, and only a few
games have been tried by playing.

| Game | Windows | Linux and Steam Deck | macOS | Tried in the real game |
|---|---|---|---|---|
| Kingdom Hearts Final Mix | Steam, Epic | Steam, Epic with Heroic | Steam and Epic with CrossOver, Epic with Heroic | Started with mods, Steam on Windows |
| Re:Chain of Memories | Steam, Epic | Steam, Epic with Heroic | Steam and Epic with CrossOver, Epic with Heroic | Not yet |
| Kingdom Hearts II Final Mix | Steam, Epic | Steam, Epic with Heroic | Steam and Epic with CrossOver, Epic with Heroic | Not yet |
| Birth by Sleep Final Mix | Steam, Epic | Steam, Epic with Heroic | Steam and Epic with CrossOver, Epic with Heroic | Started with mods, Steam on Windows |
| Dream Drop Distance HD | Steam, Epic | Steam, Epic with Heroic | Steam and Epic with CrossOver, Epic with Heroic | Not yet |
| 0.2 Birth by Sleep | Steam, Epic | Steam, Epic with Heroic | Steam and Epic with CrossOver, Epic with Heroic | Not yet |
| Kingdom Hearts III + Re Mind | Steam, Epic | Steam, Epic with Heroic | Steam and Epic with CrossOver, Epic with Heroic | Not yet |
| Melody of Memory | Epic | Epic with Heroic | Epic with CrossOver or Heroic | Its files were extracted, and mods were made with invented ones |
| 358/2 Days, PC port | Its own installer | No | No | Mods installed and removed on a copy |
| coded, PC port | Its own installer | No | No | Mods installed and removed on a copy |
| 358/2 Days, DS | With KHMelonMix | With KHMelonMix | With KHMelonMix | Started with a mod, up to the title screen |
| Re:coded, DS | With KHMelonMix | With KHMelonMix | With KHMelonMix | A mod put in a copy of the ROM, not played |

It does not matter in which language or country you bought the game: the application finds its files in
the version of Japan too. Only the version of Steam was tried in the real game. A mod that changes texts
or voices is only noticed in the language that it was made for.

The PS2, PSP and 3DS versions are not supported. The collections of videos and the closed
online and mobile games are not either.

## What a mod can change

**Every game of 1.5+2.5 and 2.8, except 0.2.** Whole files, HD textures, sounds and videos;
new files that the game does not have; [Lua scripts and DLL files](lua-backend-integration.md),
which always ask first.

**Kingdom Hearts Final Mix.** Also the [names of the resources of a map](formats/kh1-ard-resource.md).

**Kingdom Hearts II Final Mix.** Also parts of these files, without replacing them whole:

- [BAR archives](formats/kh2-bar.md), up to 16 levels inside each other.
- The tables of objects, items, shops, levels, bonuses, prizes, limits, magic, enemies,
  synthesis, sounds, voices, menus and more. Each one has its page in [formats](formats).
- [Texts](formats/kh2-message-list.md), [enemy positions](formats/kh2-spawnpoint.md),
  [scripts of an area](formats/kh2-area-script.md) and
  [scripts of objects and maps](formats/kh2-bdscript.md).
- [Pictures](formats/kh2-imgd-fac.md), made from PNG files.

When several mods change the same table, the changes of all of them are joined. If two
change the same value, the mod higher up in the profile wins.

**Birth by Sleep Final Mix.** Also [ARC archives](formats/bbs-arc.md).

**0.2 and Kingdom Hearts III.** [PAK files](unreal-pak-adapter.md).

**Melody of Memory.** [Whole files](ports-adapter.md#melody-of-memory).

**The PC ports and the DS games.** [Mod folders](ports-adapter.md), and `.days` and `.recoded`
files, which go [in a copy of the ROM](khmelonmix-integration.md).

## What does not work yet

- Connecting to Archipelago, or to other randomizers that play over the internet: that is done by
  their own programs. The [seeds of KH, KH II and BBS](archipelago.md) are added here. They have
  been prepared with the real files of the games, but not played yet.
- Changes that no format page describes. The application says so when the mod is added, or
  before playing, and never leaves a change out in silence. The only exception is a change to
  a file that the game only has in another language: there is nothing to change, so it is
  skipped.
- Mods that only come with their own installer. The catalog links to their page.
- On Linux and macOS: the PC ports, which only exist for Windows, and KHMelonMix inside the
  collection. Nothing has been tried on a real Steam Deck, or with the real games on a Mac; see
  [Linux and Steam Deck](steam-deck-validation.md) and [on a Mac](mac.md).
