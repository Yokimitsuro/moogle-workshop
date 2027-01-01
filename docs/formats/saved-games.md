# Saved games

Status: independently specified, with synthetic tests. The places marked with * were checked with
real saves; the others come from public documentation.

Numbers are little-endian. Places are from the start of the save.

## Files

**Computer.*** A PNG picture with a chunk `sqEX`:

| Place | What |
|---|---|
| `0x00` | 16 bytes that depend on the account. They never change |
| `0x10` | Entries of `0x158` bytes: name (`0x40`), created and modified (`i64`, Unix seconds), length (`u32`) |
| After the entries | The room of each entry, in the same order |

The bytes from `0x10` to `0x100` are mixed (XOR) with the 16 bytes at `0xF0`, which are zero before
mixing. The length of the chunk is a multiple of `0x400`, and the chunk has the usual check of PNG.

| Game | Entries | Room |
|---|---|---|
| Kingdom Hearts | 200 | `0x16C40` |
| Kingdom Hearts II | 100 | `0x10FC0` |
| Re:Chain of Memories | 100 | `0x3A30` |
| Birth by Sleep | 100 | `0x13C00` |
| Dream Drop Distance | 100 | `0x16600` |

**Nintendo Switch.** The same picture. Its name does not have the region: `KHFM.png`, not
`KHFM_WW.png`. The four games of the collection are in one folder, `KINGDOM HEARTS HD 1.5+2.5 ReMIX`.

**Microsoft Store.** The usual containers of Windows, in `SystemAppData\wgs`: a folder for each game with
a file of names, `container.N`, and the files themselves, whose names are numbers. Kingdom Hearts has
`KH1SaveData/SAVE0.DAT`. What is inside is not known. It is not the picture of the computer.

**PlayStation 4.** The same list without picture, mark or mixing, and with entries of `0x58` bytes.

**PlayStation 3.** A folder where each slot is a file `USR-NN`.

**PlayStation 2.*** Memory cards (`.ps2`), with or without the check of each page, and saves taken out
of one (`.psu`, and `.psv` only to read). A slot is a folder with a file of the same name. In a `.psv`
the length of the last file can be zero: it goes to the end.

## Slots

| Game | How it is known | Check |
|---|---|---|
| Kingdom Hearts Final Mix * | Length `0x16C00`, starts with `5` | None |
| Re:Chain of Memories * | Length `0x3630`, starts with `7`, `0x3620` at `8` | At `4`: CRC of what goes after `0x10` |
| Kingdom Hearts II Final Mix * | Length `0x10FC0`, starts with `KH2J`, `KH2U` or `KH2E` | At `8`: CRC of `0..8` and of what goes after `12` |
| Birth by Sleep Final Mix * | Starts with `BBSD`, version `0x1D`, `0x11E50` at `8` | At `0xC`: the sum of the numbers of what goes after `0x10` |
| Dream Drop Distance | Starts with `SOMD`, version `0x14`, or `0x10` on Nintendo 3DS * | None |

- Kingdom Hearts also has a small file for each slot, `-NN/system.bin`, with what its list shows:
  level, munny, time, place and difficulty. Both change together.
- On PlayStation 2, the name of the place in that small file is in Shift JIS, and the number of the room
  is zero. The other consoles have one byte for each letter.
- The CRC of Kingdom Hearts II has the usual polynomial, `0x04C11DB7`, from the first bit. Its table is
  different: each number is moved 255 times, not 8.
- Kingdom Hearts II has its region in the first 8 bytes. A copy takes the ones of the place where it
  goes.
- Birth by Sleep has more room on some consoles. The rest is zeros.

The places of each value are in `crates/save-editor/src/games`, one file for each game.

## Sources

Public documentation: [game-tools-collection](https://github.com/RyudoSynbios/game-tools-collection),
whose lists of items are used [with its licence](../../crates/save-editor/data/LICENSE.md);
[KingdomSaveEditor](https://github.com/Xeeynamo/KingdomSaveEditor);
[kh2fm-save-converter](https://github.com/dexedrne/kh2fm-save-converter);
[apollo-patches](https://github.com/bucanero/apollo-patches);
[kh-steam-to-switch](https://github.com/franciscoovc/kh-steam-to-switch);
[wgs-exporter](https://github.com/13xforever/wgs-exporter); and
[GPSaveConverter](https://github.com/Fr33dan/GPSaveConverter/issues/308).
