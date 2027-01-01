# Saves for each profile

A profile can have **its own saves**. They are in the game only while you play with that profile, and
yours come back by themselves when you close the game.

It works with the HD games of Steam and Epic that keep all their saves in one file: Kingdom Hearts,
Re:Chain of Memories, Kingdom Hearts II, Birth by Sleep and Dream Drop Distance.

## Use them

1. In **Profiles**, tick **Separate saves for this profile**. The profiles of
   [Archipelago seeds](archipelago.md) already have it.
2. Press **Play**. The first time there are no saves, so start a new game and save wherever you want,
   also in slot 99.
3. Close the game. The saves of the profile are kept for the next time, and yours are back.

If you take the tick off, the profile uses your saves again. Its own are kept in case you come back.

## Turn off Steam Cloud

Steam uploads the file of the saves when a game closes, so it could mix the ones of a profile with
yours. The first time, the application asks you to turn it off for that collection: in your Steam
library, right-click the game, and go to **Properties › General › Steam Cloud**. Your saves stay on
your computer.

With Epic, turn off its cloud saves too if you have them on.

## Questions

**Where are they?**
In **Settings › Saves of the profiles › Open folder**. `profiles` has the ones of each profile, and
`copies` has the last five of yours for each game, made each time before changing them.

**The computer turned off while I was playing. Where are my saves?**
Open Moogle Workshop: it puts them back. Do it before you open the game from Steam or Epic.

**What happens when I delete the profile?**
It asks you whether its saves are deleted too. If you say nothing, they stay in the folder.

**Does it work with mods that move the saves?**
No. If a mod keeps the saves in another folder, such as the option of KH2 Re:Fined, the game uses
that one.

## How it works

The saves of a game are one file for each account, such as `KHIIFM_WW.png`. Only that file changes;
the settings and the saves of the other games stay where they are.

1. Before the game starts, the file is copied to the folder of the application, and the copy is read
   again to check it.
2. A note says what is going to change. It stays until everything is back.
3. The file of the profile takes its place, or none the first time.
4. A small helper waits until the game closes. Then it keeps the file of the profile, with the one of
   the time before next to it, and puts yours back.

Each file is written apart and takes its place only when it is complete. If something stops halfway,
the note is used to finish when the application opens, or before the next game starts. If the copy of
your saves is damaged, nothing else changes and the application says so.

On Linux and on a Mac, the files are in the Windows folders of Proton, Heroic or CrossOver. This is
covered by tests and has not been tried there with the real games.
