# Playing an Archipelago seed

[Archipelago](https://archipelago.gg/) mixes the items of several games, also between players. What
you get for Kingdom Hearts is a **seed**: a `.zip` that only works with some other mods, in a certain
order. Moogle Workshop does that part for you.

| Game | Seeds |
|---|---|
| Kingdom Hearts II Final Mix | Yes |
| Kingdom Hearts Final Mix | Yes, if the seed has a `mod.yml` |
| Birth by Sleep FINAL MIX | Yes |
| The others | Not yet |

## Add your seed

1. In **Add mods**, press **Add seed** and choose the file. It can be your own `.zip`, or the one of
   the whole game (`AP_…zip`) if your seed is the only one of Kingdom Hearts in it.
2. Give its profile a name, and press the button to add it. The first time, the application also
   offers to download the mods that it needs.
3. Choose that profile for the game, and press **Play**.
4. Open the client of Archipelago and connect, as always. It is a separate program, and Moogle
   Workshop does not open it or replace it.

Each seed gets **its own profile**, so you can have several and change from one to another without
ordering anything again. When you finish one, delete its profile, with its saves if you want, and
its mod.

## The mods that a seed needs

They go in this order, and the seed is always the one at the top:

| Game | From the bottom to the top |
|---|---|
| Kingdom Hearts II | [GoA ROM Edition](https://github.com/KH2FM-Mods-Num/GoA-ROM-Edition), [Archipelago Enablers](https://codeberg.org/TopazTK/KH2-ArchipelagoEnablers), [APCompanion](https://github.com/JaredWeakStrike/APCompanion) |
| Kingdom Hearts | [KH1 Lua Library](https://github.com/gaithern/KH1-LUA-LIBRARY), [KH1 Randomizer](https://github.com/gaithern/KH1-RANDOMIZER) |
| Birth by Sleep | [KH BBS AP Lua](https://github.com/gaithern/KH-BBS-AP-LUA) |

They belong to their authors. You can change them in the profile, for example to use another version
of one of them, and add more mods, such as another look for Sora.

## Your saves

Each seed has **its own saves**, and yours are not touched: they come back when you close the game.
You can save in any slot. In Kingdom Hearts II, Archipelago Enablers also saves by itself in slot 99.

The first time, the application asks you to turn off Steam Cloud. Here is
[why, and how it works](profile-saves.md).

## If something does not work

| What you see | What to do |
|---|---|
| The seed is from an old version of the randomizer | It is not a mod yet. Convert it with the program of the randomizer, and add the mod that it gives you. |
| The file has the seeds of several players | Unzip it and choose yours. |
| The file is not a seed | It is of another game. Ask the person who made it for yours. |
| The client does not connect | Follow the guide of your game in [Archipelago](https://archipelago.gg/tutorial/). |
