# Save editor

Changes your saves, and takes them from one place to another: between Steam and Epic, between two
slots, or between the PC and a console.

Your games must be closed. A copy of the file is kept before each change, and **Undo the last
change** puts it back.

## Change a save

1. Open **Save editor**. It finds the saves of your Steam and Epic games, and the ones of the
   profiles with [saves of their own](profile-saves.md).
2. Choose a game, and press **Edit** on a save.
3. Change what you want and press **Save changes**.

| Game | What you can change |
|---|---|
| Kingdom Hearts Final Mix | Munny, difficulty, the level and the numbers of each character, magic and items |
| Re:Chain of Memories | Level, experience, HP, CP, AP and Moogle Points |
| Kingdom Hearts II Final Mix | Munny, difficulty, level, boosts, magic, Drive Forms, summons and items |
| Birth by Sleep Final Mix | Munny, difficulty, level, experience, medals and Arena Level |
| Dream Drop Distance | Munny, difficulty, and the level, experience and Drop Points of Sora and Riku |

- A level does not change the rest. If you want the HP and the strength of level 99, change them too.
- Key items are not in the list, because they could break the story.
- If Steam asks which saves you want to keep, choose the ones of this computer.

0.2 and Kingdom Hearts III have their saves encrypted, so they are not here.

## Move a save

Press **Copy** on a save and choose where it goes. In the games of the PC and of Nintendo Switch it can
go to a new slot, or take the place of another save. The game must have saved there at least once.

On the other consoles, the new save always takes the place of one that is already there, because each
console signs its own files. Save in any slot of the game first, and use that one.

| From or to | What to open | Games |
|---|---|---|
| Nintendo Switch | The copy that JKSV makes: its folder, or the `.zip` | Final Mix, Re:Chain of Memories, II Final Mix and Birth by Sleep Final Mix |
| Nintendo Switch 2 | The same | All the ones of the table above |
| PCSX2 | The memory card, such as `Mcd001.ps2`, or its folder | Final Mix and II Final Mix+ |
| PlayStation 2 | The save as `.psu`, or the whole memory card | Final Mix and II Final Mix+ |
| PSP and PPSSPP | The folder of the save, decrypted | Birth by Sleep Final Mix |
| RPCS3 | The folder of the save, in `dev_hdd0/home/00000001/savedata` | Final Mix, II Final Mix and Birth by Sleep Final Mix |
| PlayStation 3 | The folder of the save, decrypted | The same as RPCS3 |
| PlayStation 4 | The file of the game, decrypted | All the ones of the table above |

- **PlayStation 3 and 4 encrypt their saves.** Use a program such as
  [Apollo Save Tool](https://github.com/bucanero/apollo-ps3) to decrypt the save before you open it
  here, and to encrypt it again for your console and your account.
- **PPSSPP** writes saves without encryption when `EncryptSave = False` is in its `ppsspp.ini`.
- A `.psv` file can be read, but not changed.
- The first versions of these games, without *Final Mix*, have other saves. The application says so
  and does not use them.
- Re:Chain of Memories for PlayStation 3 writes its numbers the other way round, so its saves do not
  work on the PC.
- The Nintendo 3DS version of Dream Drop Distance can be changed, but not taken to the PC.

**Save to a file** writes one save in a file of its own, to keep it or to give it to someone. Open it
later with **Open file**.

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

The saves of the Xbox app for Windows are looked for in
`%LOCALAPPDATA%\Packages\39EA002F.KH1.52.5_n746a19ndrrjg\SystemAppData\wgs`. Nobody has published what
is inside them, so they may not be readable yet. If the application says so, you can help: open
[an issue](https://github.com/Yokimitsuro/moogle-workshop/issues) and attach the largest files of that
folder. The name of the folder has the number of your account, so leave it out.

When they can be read, saves can be copied from there to another place. They are not changed in their
place, because the cloud of Xbox would not know about it.

## What has been tried

Nothing has been tried by playing yet, so keep a copy of the saves of your console.

| | Checked with |
|---|---|
| Kingdom Hearts, Re:Chain of Memories and Birth by Sleep on PC | Real saves of Steam: read, changed, copied and undone. The checks of the files are right |
| Kingdom Hearts II on PC | Two real saves, one of the start of the game and one of level 99, the same way |
| Kingdom Hearts and II on PlayStation 2 | A real save of each one, as `.ps2`, `.psu` and `.psv`: changed, and copied to the PC and back |
| Birth by Sleep on PSP | A real save: copied to the PC and back, and it is the same |
| Dream Drop Distance on Nintendo 3DS | A real save: read and changed |
| Nintendo Switch | Invented copies, as a folder and as `.zip`. Other people have used [saves of Steam](https://github.com/franciscoovc/kh-steam-to-switch) on a real console, and its files are the same |
| Nintendo Switch 2 and Microsoft Store | Nothing yet |
| Dream Drop Distance on PC, PlayStation 3 and PlayStation 4 | Invented saves, made from what other people have published |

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
