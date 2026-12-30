# KH2 object and map scripts (BDX)

Status: experimental independent implementation.

`formats-kh2-bdscript` turns the text of a script into the program that the game runs, for a
`Bdx` entry of a BAR or for a whole BDX file. It is done when the mod is imported, so the
package only has the finished program. No other program is used.

## The program

All integers are little-endian.

| Offset | Width | Meaning |
|---:|---:|---|
| `0x00` | 16 | Name, in ASCII, filled with zeros |
| `0x10` | 4 | Size of the work memory. It is never smaller than what `.bss` reserves |
| `0x14` | 4 | Size of the stack |
| `0x18` | 4 | Size of the temporary memory |
| `0x1C` | 8 each | Triggers: a key and an address, both of 4 bytes |
| after them | 8 | Zeros, the end of the triggers |
| after that | variable | Instructions and data |

An address of the program counts words of 16 bits from `0x10`, not bytes from the start of
the file. An address of `.bss` counts bytes from the start of the work memory.

An instruction is one word, and some have one or two words more for a value. A jump keeps the
distance from the end of the instruction. `instructions.rs` has the number and the values of
each instruction. Most of them have two names, and both are accepted.

## The text

It starts with a header between two lines `---`, and the program goes after it:

```text
---
Name: example
WorkSize: 0
StackSize: 64
TempSize: 64
Triggers:
- Key: 0
  Addr: START
---
SPEED equ 5
 section .text
START:
 push SPEED ; a comment
 ret
```

- `section .text` has the program, and `section .bss` only reserves memory.
- `NAME equ 5` declares a number, which can be used before that line. `NAME:` is a label.
- `db` writes bytes and texts between single quotes, and `dw` words. `resb` and `resw` reserve
  bytes and words.
- `%include "file"` adds another file. Its path is relative to the file that names it.
- `IsEmpty: true` in the header, without a program, gives an empty file.

## Errors and limits

An unknown instruction, a repeated or missing label, a value that does not fit, and an
included file outside the mod stop the import. The message says the file and the line.

A file can have 2 MiB and all of them 8 MiB, with 256 files, 32 levels of `%include` and one
million lines with content. The finished program can have 8 MiB.
