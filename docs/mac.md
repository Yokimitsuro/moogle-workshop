# Games on a Mac

Status: written and covered by tests. It has not been tried with the real games.

The collections only exist for Windows. On a Mac they need a program that runs them, and the
application works with the two that keep the games in order:
[CrossOver](https://www.codeweavers.com/crossover) and
[Heroic](https://heroicgameslauncher.com/). The DS versions do not need any of them: see
[KHMelonMix](khmelonmix-integration.md).

## Before you start

The games can fail there without any mod. CrossOver
[gives 1.5+2.5 three stars of five](https://www.codeweavers.com/compatibility/crossover/kingdom-hearts-hd-15-25-remix),
with limited functionality. It was tried with version 26.3, and only two people had voted when
this was written. In
[its forum](https://www.codeweavers.com/compatibility/crossover/forum/kingdom-hearts-hd-15-25-remix)
there is a player whose games close when they start, and another who sees a blue screen instead
of the last scene of Kingdom Hearts II, after beating the data of Xemnas. If something fails,
try the same without mods first.

## How a game starts

### Steam and Epic, in CrossOver

CrossOver keeps the Windows programs in folders called bottles, inside
`~/Library/Application Support/CrossOver/Bottles`. In each one the application looks for:

- the libraries of Steam, in `Program Files (x86)/Steam` and `Program Files/Steam`;
- the list of games of the launcher of Epic: `installations.jsonl`, or `LauncherInstalled.dat` in
  the old one.

They have paths of Windows inside, such as `D:\SteamLibrary`. The bottle says where each disk
is on the Mac.

The game starts with the `wine` of CrossOver, in the bottle that has it. CrossOver must be in
the folder Applications. A game of Steam needs the Steam of that bottle open. Melody of Memory
checks the account of the player, so the launcher of Epic starts it.

A folder chosen by hand can be in any place. It starts in the bottle that has it in its lists,
or in the only one that there is.

### Epic, with Heroic

It is the same as [on Linux](steam-deck-validation.md#epic-with-heroic). The folder of Heroic is
`~/Library/Application Support/heroic`, and the player can choose Wine, CrossOver or the Game
Porting Toolkit there.

### Common to all of them

The loaders have the same names as on Linux, and `WINEDLLOVERRIDES` tells Wine to use them. What
Wine says of the last game is saved in `last-game.log`, in the log folder of the application.
The running programs come from `ps`, including the ones of Windows, so files do not change while
a game is open.

## Already covered

- The application is built and tested on a Mac in every CI run.
- With a real Wine on a Mac with an Apple processor, small programs took the place of the games
  and of the `wine` of CrossOver. The application found them in a bottle and in Heroic, started
  them, did not change mods while they were open, and closed the loading screen.

## Not supported on a Mac

- The PC ports, which only exist for Windows.
- Installing [tools](tools.md): the catalog only opens their page.

## Required before marking it supported

1. Find the collections of Steam and Epic in CrossOver, and the ones of Heroic.
2. Start each game with and without mods: files, Lua scripts and native mods.
3. Check that Exit closes the loading screen, and that the controller works.
4. Repeat it on a Mac with an Apple processor and on one with Intel.
