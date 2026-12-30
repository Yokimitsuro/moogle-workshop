# Unreal Engine 4 PAK files

The PAK files of Kingdom Hearts III and 0.2, in `crates/formats-unreal-pak`. The names of the fields are
the ones of the public documentation of the engine. All the numbers are little-endian.

## End of the file

The last 45 bytes say where the list of files is:

| Offset | Size | Meaning |
|---|---:|---|
| `0x00` | 1 | `1` when the list is encrypted |
| `0x01` | 4 | `0x5A6F12E1` |
| `0x05` | 4 | Version. The reader accepts 3 to 7, and the writer makes 4 |
| `0x09` | 8 | Where the list begins |
| `0x11` | 8 | Size of the list |
| `0x19` | 20 | SHA-1 of the list, before its encryption |

## List of files

It has the base folder, which is `../../../`, the number of files, and one record for each file:

| Size | Meaning |
|---:|---|
| 4 + n | Path: its length and its letters. A negative length means UTF-16 |
| 8 | Where the file begins, counting its own copy of this record |
| 8 | Size inside the PAK |
| 8 | Real size |
| 4 | Compression: `0` for none, `1` for zlib |
| 20 | SHA-1 of the stored bytes |
| 4 + 16n | Only with compression: the start and the end of each block |
| 1 | `1` when the file is encrypted |
| 4 | Size of an open block |

The record is repeated before the contents of each file, without the path. Since version 5 the blocks
are counted from the start of the file, and before it, from the start of the PAK.

## Encryption

AES-256 in blocks of 16 bytes, each one on its own. The encrypted parts are padded to a multiple of 16.
The person writes the key, in hexadecimal or in Base64. The SHA-1 of the list says whether it is the
right one, so a wrong key never gives wrong files.

## Limits and checks

- The list can have 512 MiB, and a block 64 MiB.
- Every place must be inside the PAK, and every path inside the folder of the game.
- The files that the writer makes have no compression and no encryption.

The tests use invented PAK files and an invented key.
