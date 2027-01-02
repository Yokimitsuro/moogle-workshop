# Saved games

Status: independently specified, with synthetic tests. The places marked with * were checked with
real saves; the others come from public documentation.

Numbers are little-endian, except in Re:Chain of Memories for PlayStation 3. Places are from the start
of the save.

## Files

**Computer.*** A PNG picture with a chunk `sqEX`:

| Place | What |
|---|---|
| `0x00` | 16 bytes that depend on the account. They never change |
| `0x10` | Entries of `0x158` bytes: name (`0x40`), created and modified (`i64`, Unix seconds), length (`u32`) |
| After the entries | The room of each entry, in the same order |

The bytes from `0x10` to `0x100` are mixed (XOR) with the 16 bytes at `0xF0`, which are zero before
mixing. On some computers the name and the dates of the first entry are mixed again with another key,
that is not written anywhere.* Most of it can be worked out from the names of the other saves, but not
the number. The length of the chunk is a multiple of `0x400`, and the chunk has the usual check of PNG.

| Game | Entries | Room |
|---|---|---|
| Kingdom Hearts | 200 | `0x16C40` |
| Kingdom Hearts II | 100 | `0x10FC0` |
| Re:Chain of Memories | 100 | `0x3A30` |
| Birth by Sleep | 100 | `0x13C00` |
| Dream Drop Distance | 100 | `0x16600` |

**Nintendo Switch.** The same picture. Its name does not have the region: `KHFM.png`, not
`KHFM_WW.png`. The four games of the collection are in one folder, `KINGDOM HEARTS HD 1.5+2.5 ReMIX`.
Switch 2 has the same ones.*

**Microsoft Store.** The usual containers of Windows, in `SystemAppData\wgs`: a folder for each game with
a file of names, `container.N`, and the files themselves, whose names are numbers. After a header of 8
bytes, each name has 128 bytes of UTF-16, the code of the file in the cloud and the one of its name here.

Each game has one file, such as `KH1SaveData/SAVE0.DAT`: the MD5 of the rest (16 bytes), and the same list
as on a computer, without the mark and without mixing. The one of Kingdom Hearts always has 16 MiB: after
the MD5 go the length of the compressed data (`u32`), 12 zeros, and the list compressed with zlib.

**PlayStation 4.** The same list without picture, mark or mixing, and with entries of `0x58` bytes.

**PlayStation 3.*** A folder where each slot is a file `USR-NN`, or `SAVEDATA.DAT` in Birth by Sleep.

**0.2 Birth by Sleep.*** One file with all the slots: `SAVE`, two numbers, and from `0xB0` a hundred rooms
of `0x3B40` bytes. The first one is for what the game saves by itself. On PlayStation 4 the file is like
that. On a computer it is locked, and inside a picture like the ones of the other games.

**Kingdom Hearts III.** One file for each slot, `KHIII_slotN.bin` on a computer. On a console, and on the
Microsoft Store, it starts with `S@vE`. On a computer it is locked. On Nintendo Switch 2* it is
`data/slotN.z`: the length of the save (`u32`), and the save compressed with zlib. The last version of
PlayStation 4 is `data/slotN.bin`, `0x1E0` bytes shorter than the others. Next to the saves, `system.bin`
has the settings, and there is a folder with the photos.

**The lock.*** The data, with zeros until its length is a multiple of 16, encrypted with AES-256 in ECB mode.
Then go how many zeros were added (one byte) and the MD5 of the data without them. The key has 32 letters
that come from the number of the account and from a text that each game has; see
`crates/save-editor/src/lock.rs`. Everybody has the same account in Kingdom Hearts III of Epic Games.

**PlayStation 2.*** Memory cards (`.ps2`), with or without the check of each page, and saves taken out
of one (`.psu`, and `.psv` only to read). A slot is a folder with a file of the same name. In a `.psv`
the length of the last file can be zero: it goes to the end.

**Nintendo DS.*** The whole memory of the cartridge, `0x10000` bytes. The PC ports have the same file. It
starts with the title of the game four times: `KH358DAY` or `KHRECODE`. From `0x20` go the saves, and each
one is there twice, one copy after the other. The game uses the second one when the first is damaged, so
both are always written. An empty place has 32 zeros. The 358/2 Days port has more saves, from the
fourth on, in `saves/slots/slotNN.sav`: only the two copies.

| Game | Saves | Length of a copy | Room of a copy |
|---|---|---|---|
| 358/2 Days | 3 | `0x1CC4` | `0x2018` |
| Re:coded | 2 | `0x3778` | `0x3C18` |

**Game Boy Advance.*** The whole memory of the cartridge, `0x8000` bytes, with `KHCOM_BACKUP_VER` at `0x10`.
After it goes `00000012`, or `00000013` in Europe. Each save starts with the same text.
The list of the game starts at `0x30`: eight bytes for each save, with the floor, the world, the level, a
number that nobody knows, and the time in seconds (`u32`). The check of the list is at `0x28` and covers
`0x00` to `0x50`.

| Save | Starts at | Length |
|---|---|---|
| Sora 1 and 2 | `0x2F20` and `0x4D48` | `0xF14` |
| Riku 1 and 2 | `0x1EC0` and `0x26F0` | `0x418` |

A place with a save starts with `K`. After each one there is room for a second copy. It is only written
when it was like the first one.

**Melody of Memory.*** `backup.inf` is [MessagePack](https://msgpack.org), made small with Deflate and
encrypted with AES-256, with a password that comes from the number of the account. Before it goes its
length (`u32`). Next to it there are a second copy, `backup.inf.mrr`, and the MD5 of each one, with `.sum`
at the end of its name. See `crates/save-editor/src/games/melody/cover.rs`.

## Slots

| Game | How it is known | Check |
|---|---|---|
| Kingdom Hearts Final Mix * | Length `0x16C00`, starts with `5` | None |
| Kingdom Hearts, the first one * | The same length, starts with `4` | None |
| Chain of Memories * | By its place in the cartridge | At `0x18`: the sum of its numbers of two bytes, modulo `0xFFFF`, with all the bits turned |
| Re:Chain of Memories * | Length `0x3630`, starts with `7`, `0x3620` at `8` | At `4`: CRC of what goes after `0x10` |
| Kingdom Hearts II Final Mix * | Length `0x10FC0`, starts with `KH2J`, `KH2U` or `KH2E` | At `8`: CRC of `0..8` and of what goes after `12` |
| Kingdom Hearts II, the first one * | Length `0xB4E0`, or `0xB830` in Japan. The same start | The same |
| Birth by Sleep Final Mix * | Starts with `BBSD`, version `0x1D`, `0x11E50` at `8` | At `0xC`: the sum of the numbers of what goes after `0x10` |
| Birth by Sleep, the first one * | Version `0x1C`, `0x11B40` at `8`. The one of Japan is `0x18`, and nobody has said how it is | The same |
| 0.2 Birth by Sleep * | Length `0x3B40`, the first bit is set | None. The MD5 of the file is enough |
| Kingdom Hearts III * | Starts with `S@vE`, and at `4` has `0x94F4D8`, or `0x94F2F8` on PlayStation 4 | At `0xC`: CRC of what goes after `0x10` |
| Dream Drop Distance * | Starts with `SOMD`, version `0x14`, or `0x10` on Nintendo 3DS | None |
| 358/2 Days * | Starts with `A6 92 F5 C8` | At `4`: SHA-1 of what goes after `0x18` |
| Re:coded * | Starts with `A3 93 F7 C3` | At `4`: SHA-1 of what goes after `0x18` |
| Melody of Memory * | By the names of its values, such as `itemInfo` and `partyInfo` | None. The MD5 of the file is enough |

- Kingdom Hearts also has a small file for each slot, `-NN/system.bin`, with what its list shows:
  level, munny, time, place and difficulty. Both change together.
- In that small file, the name of the place is at `0x14` and the difficulty at `0x38`. In the first version
  of America and Europe the name is at `0x18`. The number before it is most likely the difficulty: it is
  zero in the saves that we have, and they are all Normal. The first version of Japan has the name at
  `0x14` and no difficulty.*
- The first Kingdom Hearts has its difficulty at `0x16418`, and only two: Normal and Expert. The one of Japan
  does not have any. The rest is where Final Mix has it.
- The first Kingdom Hearts II has less room between its things. `crates/save-editor/src/games/kh2.rs` says
  where each part starts in the three versions.
- The European games of PlayStation 2 count 50 for each second of play, and the others 60. The name of the
  save says it in Kingdom Hearts (`BESCES`), and its first bytes in II (`KH2E`).
- On PlayStation 2, the name of the place in that small file is in Shift JIS, and the numbers of the world
  and the room are zero. The other consoles have one byte for each letter.
- The names of the three decks of both Chain of Memories have 20 bytes: from `0xCAE`, one every `0xE0`, on
  Game Boy Advance, and from `0x2904`, one after the other, in Re:Chain of Memories. America has two bytes
  for each letter on Game Boy Advance and one on PlayStation 2, Europe has one, and Japan has Shift JIS.
  A name has 8 letters at most. A copy writes it with the letters of the place where it goes.*
- The CRC of Kingdom Hearts II has the usual polynomial, `0x04C11DB7`, from the first bit. Its table is
  different: each number is moved 255 times, not 8.
- Kingdom Hearts II has its region in the first 8 bytes. A copy takes the ones of the place where it
  goes.
- Re:Chain of Memories for PlayStation 3 has the same save, but its numbers are big-endian. The ones to
  turn are in `crates/save-editor/src/games/recom/order.rs`.
- 358/2 Days also keeps which items the player has ever had. A new item is noted there too. The panels
  that are placed also count as owned, so there cannot be fewer than those.
- Birth by Sleep has more room on some consoles. The rest is zeros. Its difficulty is only the two highest
  bits of its byte.*
- Kingdom Hearts III also keeps all the munny that the player has had, and what was spent. The munny is the
  difference, so the three have to agree.
- Kingdom Hearts III has 60 parts that start with a name of 8 bytes, which is a number that changes with
  each version of the game. The first one is at `0xCAB8`. On PlayStation 4, 30 of them have `0x3328` bytes
  and the others `0xC50`. On a computer and on Nintendo Switch 2, each one has 8 more bytes after its name,
  all zeros. The rest is the same, so a copy adds or removes them, and keeps the version and the names of
  the save that was there.
- 0.2 and Kingdom Hearts III write their date in the save, with the clock of the player.

The places of each value are in `crates/save-editor/src/games`, one file for each game.

The limits of the numbers are there too. The ones of munny, experience, levels and items are the ones that
the games check. HP, MP, CP, Attack Points, Dark Points and the Arena Level go up to the most that a player
can get, from the level tables of the game or the [Kingdom Hearts Wiki](https://www.khwiki.com/Stats).

The editor does not show a number if its limit is not known:

- The munny and the experience of Kingdom Hearts III.
- The experience of both Chain of Memories.
- The HP and MP of the characters that join Sora in each world, in Kingdom Hearts without Final Mix.

## Sources

Public documentation: [game-tools-collection](https://github.com/RyudoSynbios/game-tools-collection),
whose lists of items are used [with its licence](../../crates/save-editor/data/LICENSE.md);
[KingdomSaveEditor](https://github.com/Xeeynamo/KingdomSaveEditor);
[kh2fm-save-converter](https://github.com/dexedrne/kh2fm-save-converter);
[apollo-patches](https://github.com/bucanero/apollo-patches);
[kh-steam-to-switch](https://github.com/franciscoovc/kh-steam-to-switch);
[wgs-exporter](https://github.com/13xforever/wgs-exporter); [GPSaveConverter](https://github.com/Fr33dan/GPSaveConverter/issues/308);
[savebridge](https://github.com/furqanagwan/savebridge); and
[kh3-save-editor](https://github.com/thirteenth-order/kh3-save-editor).
