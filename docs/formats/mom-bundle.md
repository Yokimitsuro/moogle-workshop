# Encrypted Unity files of Melody of Memory

Most of the files of `StreamingAssets/AssetBundles` are normal Unity files, which begin with `UnityFS`,
inside a small wrapper of the game. `crates/formats-mom-bundle` opens and closes that wrapper. What is
inside is not read.

| Offset | Size | Meaning |
|---|---:|---|
| `0x00` | 8 | First half of the salt |
| `0x08` | 8 | Second half of the initial vector |
| `0x10` | 8 | First half of the initial vector |
| `0x18` | 8 | Second half of the salt |
| `0x20` | n | Contents: AES-128 in CBC mode, with PKCS #7 padding |

The key of each file comes from the password of the game, in UTF-8, and the salt: PBKDF2 with
HMAC-SHA-1, 1,000 rounds and 16 bytes.

- The password is not in this repository. The person writes it.
- A file that does not begin with `UnityFS` after opening it means that the password is another one.
- The 32 bytes of a new file come from the SHA-256 of its contents, so the same file always gives the
  same result.
- Some files of `AssetBundles` are not encrypted. The game decides by the name, so a changed file must be
  like the original.

It was checked with 3,121 files of an owned installation: opening and closing each one gives the same
bytes when the 32 first ones are kept. The tests use invented files and an invented password.
