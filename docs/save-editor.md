# Save editor

Changes your saves, and takes them from one place to another: between Steam and Epic, between two
slots, or between the PC and a console.

Your games must be closed. A copy of the file is kept before each change, and **Undo the last
change** puts it back.

## Change a save

1. Open **Save editor**. It finds the saves of your games of Steam, Epic and the Microsoft Store, the
   ones of KHMelonMix and of the 358/2 Days port, and the ones of the profiles with
   [saves of their own](profile-saves.md).
2. Choose a game, and press **Edit** on a save.
3. Change what you want and press **Save changes**.

| Game | What you can change |
|---|---|
| Kingdom Hearts Final Mix | Munny, difficulty, the level and the numbers of each character, magic and items |
| Kingdom Hearts II Final Mix | Munny, difficulty, level, boosts, magic, Drive Forms, summons and items |
| Birth by Sleep Final Mix | Munny, difficulty, level, experience, medals and Arena Level |
| Kingdom Hearts, II and Birth by Sleep without Final Mix | The same, except what they do not have: Limit Form, the Critical Mode of II, and some items |
| Chain of Memories and Re:Chain of Memories | Level and HP of Sora and Riku; CP and Moogle Points of Sora; Attack Points and Dark Points of Riku |
| Dream Drop Distance | Munny, difficulty, and the level, experience and Drop Points of Sora and Riku |
| 0.2 Birth by Sleep | Difficulty, level, experience and the items that heal |
| Kingdom Hearts III | Difficulty and level |
| 358/2 Days | Munny, heart points, experience, difficulty, and all the panels: levels, magic, abilities, weapons and accessories |
| Re:coded | Munny, experience, Stat Matrix chips, finish commands, Keyblades, accessories and the items that heal |
| Melody of Memory | The level of each team and of the moogle, items and materials |

- Each number has the limits of its game, such as 120 HP in Kingdom Hearts II. The editor does not accept
  more, or less. The numbers whose limit nobody knows are not there, such as the munny of Kingdom Hearts III.
- A level does not change the rest. If you want the HP and the strength of level 99, change them too.
- In 358/2 Days and Re:coded, your level is the **Level Up** panels or chips that you place. Get more of
  them here, and place them in the game.
- Key items are not in the list, because changing them could break the story.
- If Steam asks which saves you want to keep, choose the ones of this computer.
- On a PC, 0.2, Kingdom Hearts III and Melody of Memory lock their saves with the number of your account.
  The application reads it from the folder where the game keeps them, so open them there.
- 358/2 Days and Re:coded can have several saves on your computer. **KHMelonMix · Steam** is the one that
  KHMelonMix uses when you open it from the launcher of 1.5+2.5, **KHMelonMix** is the one that it uses from
  this application, and **Days PC** is the one of the PC port. Change the one that you play with, or copy one
  to another.
- Some computers hide the name of the first save of a game. It is in the list as **Save without a
  number**, and you can use it like the others.

## Move a save

Press **Copy** on a save and choose where it goes. On the PC, Nintendo Switch, PlayStation 4 and Nintendo
DS it can go to a new slot, or take the place of another save. The game must have saved there at least
once.

On the other consoles, and in Kingdom Hearts III and Melody of Memory, the new save always takes the
place of one that is already there. Save in any slot of the game first, and use that one.

| From or to | What to open | Games |
|---|---|---|
| Nintendo Switch | The copy that JKSV makes: its folder, or the `.zip` | Final Mix, Re:Chain of Memories, II Final Mix and Birth by Sleep Final Mix |
| Nintendo Switch 2 | The same. For Kingdom Hearts III, the folder | The ones of 1.5+2.5 and 2.8, and Kingdom Hearts III |
| PCSX2 | The memory card, such as `Mcd001.ps2`, or its folder | Kingdom Hearts, Re:Chain of Memories and II, with and without Final Mix |
| PlayStation 2 | The save as `.psu`, or the whole memory card | The same as PCSX2 |
| PSP and PPSSPP | The folder of the save, decrypted | Birth by Sleep, with and without Final Mix |
| RPCS3 | The folder of the save, in `dev_hdd0/home/00000001/savedata` | Final Mix, Re:Chain of Memories, II Final Mix and Birth by Sleep Final Mix |
| PlayStation 3 | The folder of the save, decrypted | The same as RPCS3 |
| PlayStation 4 | The file of the game, decrypted, or the folder or the `.zip` with all of them. For Kingdom Hearts III, the folder | The ones of 1.5+2.5 and 2.8, and Kingdom Hearts III |
| Nintendo DS, and its emulators | The `.sav` file | 358/2 Days and Re:coded |
| Game Boy Advance, and its emulators | The `.sav` file | Chain of Memories |
| PC ports of the DS games | `saves/khdays.sav` or `saves/recoded.sav`, in the folder of the port | The same. The file is like the one of the DS |

- **PlayStation 3 and 4 encrypt their saves.** Use a program such as
  [Apollo Save Tool](https://github.com/bucanero/apollo-ps3) to decrypt the save before you open it
  here, and to encrypt it again for your console and your account.
- **PPSSPP** writes saves without encryption when `EncryptSave = False` is in its `ppsspp.ini`.
- A `.psv` file can be read, but not changed.
- **A game and its Final Mix have different saves.** One cannot go to the other. The games on PC are
  Final Mix, so their saves only go to a PlayStation 2 or a PSP with Final Mix. Re:Chain of Memories is
  the same everywhere. II also has a different save in the first version of Japan.
- The first version of Birth by Sleep of Japan is the only one that cannot be used.
- In Chain of Memories, a save of Sora takes the place of one of Sora, and one of Riku the place of one of
  Riku.
- In both Chain of Memories, the names of your decks go with the save, also to another region. Only a name
  in Japanese cannot go to the other versions, which do not have those letters: it will be `Deck 1`,
  `Deck 2` or `Deck 3`.
- A copy in a `.rar` or `.7z` has to be unpacked first, and so does a `.zip` of Kingdom Hearts III.
- Melody of Memory is also on consoles. Its saves can be opened when they are not encrypted, but we have
  not seen a real one yet.
- The Nintendo 3DS version of Dream Drop Distance can be changed, but not taken to the PC.

**Save to a file** writes one save in a file of its own, to keep it or to give it to someone. Open it
later with **Open file**. In Chain of Memories, the file has the four saves of the cartridge.

### Give a save to another person

1. Press **Copy** on your save, then **Save to a file**, and send them that file.
2. They press **Import save** and choose that file. The application knows which game it is, and asks only
   for the slot, or also for the store when they have the game in several.

The save becomes one of their account. They need to have saved once in that game, as with a console, and
it does not matter if the two of you have it in different stores.

0.2, Kingdom Hearts III and Melody of Memory lock the file of the game with your account, so send the one
that **Save to a file** makes, not that one. If a locked file is all you have, put it in a folder whose
name is the number of the account of that person, and open it there.

### Nintendo Switch

The console does not let you take the saves out, so you need one with custom firmware and
[JKSV](https://github.com/J-D-K/JKSV). Save in the game at least once before you start.

1. In JKSV, choose your user and the game, and make a new backup.
2. Take the `.zip` from `JKSV` on the SD card to your PC. Keep another copy of it.
3. Press **Open file** here and choose it. You do not need to unpack it. Every game of the collection
   appears on its own, and you can change its saves or copy others there.
4. Put the `.zip` back where it was, and restore it with JKSV.

- The games of the **cloud version** keep their saves at Square Enix, so nobody can take them out.
  The ones that are installed on the console are others, and they do not see those saves.
- To go from a Switch to a Switch 2, use the transfer of Nintendo.

### Microsoft Store

The saves of the Xbox app for Windows are in the list with the others, and can be copied from there to
another place. They are not changed in their place, because the cloud of Xbox would not know about it.

If you take one of its files out with another program, such as
[wgs-exporter](https://github.com/13xforever/wgs-exporter), you can change it and copy saves to it.

## What has been tried

The application reads the changed saves again and everything is in its place. Only the ones of Kingdom
Hearts III on PC have been opened in the game. Keep a copy of the saves of your console.

| | Checked with |
|---|---|
| Kingdom Hearts, Re:Chain of Memories and Birth by Sleep on PC | Real saves of Steam: read, changed, copied and undone. The checks of the files are right |
| Kingdom Hearts II on PC | Two real saves, one of the start of the game and one of level 99, the same way |
| 0.2 Birth by Sleep on PC | Real saves of Steam: read, changed and copied. Only what was asked for changes |
| Kingdom Hearts Final Mix and II Final Mix+ on PlayStation 2 | A real save of each one, as `.ps2`, `.psu` and `.psv`: changed, and copied to the PC and back |
| Birth by Sleep on PSP | A real save: copied to the PC and back, and it is the same |
| Dream Drop Distance on Nintendo 3DS | A real save: read and changed |
| The first Kingdom Hearts on PlayStation 2 | A real save of America, one of Europe and one of Japan, as `.psu`: changed, and copied from each one to the others |
| The first Kingdom Hearts II on PlayStation 2 | Two real saves of America, two of Japan and one of Europe: changed, and copied between America and Europe and between the two of Japan |
| Re:Chain of Memories on PlayStation 2 | A real save of America and one of Japan: changed, and copied from one to the other |
| Birth by Sleep on PSP, the first version | A real save of Europe: read and changed |
| Chain of Memories on Game Boy Advance | A real cartridge of America, one of Europe and one of Japan: changed, and copied from each one to the others |
| Nintendo Switch | Invented copies, as a folder and as `.zip`. Other people have used [saves of Steam](https://github.com/franciscoovc/kh-steam-to-switch) on a real console, and its files are the same |
| The games of 1.5+2.5 and 2.8 on PlayStation 4 | Real saves of each one: changed. All of them except the ones of Dream Drop Distance also copied to the PC |
| Kingdom Hearts III on PlayStation 4 | Real saves of its last version: changed, copied from one slot to another, turned into the ones of Nintendo Switch 2 and back, and taken to the PC |
| Kingdom Hearts III on PC | The game of Epic loads three saves that came from PlayStation 4 |
| Kingdom Hearts, II and Birth by Sleep on PlayStation 3 | A real save of each one: read |
| Nintendo Switch 2 | Real copies with saves of Kingdom Hearts, II, Birth by Sleep, Dream Drop Distance, 0.2 and III: changed. The ones of Kingdom Hearts, II, Birth by Sleep and 0.2 also copied to the PC and back |
| Re:Chain of Memories on PlayStation 3 | A real save: read, changed and copied to the PC |
| 358/2 Days and Re:coded | Real saves of KHMelonMix and of the PC ports: read, changed, and copied from one to the other |
| Melody of Memory on PC | A real save of Epic: read and changed |
| A save for another person | Invented saves of two accounts, in Kingdom Hearts, Re:Chain of Memories, II, Birth by Sleep, 0.2, III and Melody of Memory: the file of the second person is exactly as if the save was theirs |
| Microsoft Store, Dream Drop Distance on PC, and Melody of Memory on consoles | Invented saves, made from what other people have published |

If one does not work, [tell us](https://github.com/Yokimitsuro/moogle-workshop/issues).

## How it works

- `crates/save-editor` knows what a save is by looking inside, never by its name. The
  [format of the saves](formats/saved-games.md) has every place that it changes.
- Only the bytes of what the player changes are written, and the check that some games have. What is
  not known stays as it was.
- In a `.zip`, only the file of the game is written again. The others stay as they were.
- A save of another computer never brings the mark of its account: that is in the file, not in the
  save.
- The copies are in the folder of the saves of the profiles, in `edited`: the last ten of each file.
  **Settings › Saves of the profiles** opens it. If the game has saved after the change, undoing
  it would lose what was played, so the application refuses.
- Nothing is written while a game or an emulator is open.
