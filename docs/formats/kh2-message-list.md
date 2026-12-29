# KH2 message-list format

Status: independently implemented for bounded system-message patching. The PC
adapter can decode the containing base asset in all three observed storage modes
before rebuilding it transactionally.

## Sources and scope

The layout and international system-character mapping are based on the public
format and text-editor documentation at <https://openkh.dev/kh2/file/type/msg.html>
and <https://openkh.dev/tool/GUI.Kh2TextEditor/>. No third-party implementation
source was used.

This document covers the decoded message-list payload selected from a BAR entry.
It does not describe the outer BAR or PC HED/PKG storage layers.

## Binary layout

All integers are little-endian.

| Offset | Type | Meaning |
| ---: | --- | --- |
| `0x00` | `u32` | magic, exactly `1` |
| `0x04` | `u32` | number of directory records |
| `0x08` | records | sorted `(message_id: u32, text_offset: u32)` pairs |

Each text offset is absolute from the beginning of the payload and must point
past the directory. Text is terminated by command byte `0x00`. Control bytes
`0x00..0x1f` have fixed documented lengths; a truncated command, unterminated
text, duplicate or descending ID, out-of-range offset, or overlapping message
range is rejected.

## Declarative patches

The bounded YAML input is a sequence. Each item has a numeric or `0x`-prefixed
`id` and one or more language columns (`en`, `fr`, `gr`, `it`, `sp`, `jp`). The
recipe chooses exactly one column. IDs may replace existing messages or add new
ones; untouched message byte strings are preserved. A single UTF-8 byte-order
mark is accepted only at the beginning of the YAML document.

The texts of the Japanese scenes (`je`) use other letters. They are accepted and left out,
and the review of the mod says so.

International system text supports the documented Latin letters, digits,
punctuation, symbols and accented characters plus these explicit commands:

- `{:reset}` and `{:clear}`
- `{:color #RRGGBBAA}`, also without `#`
- `{:scale N}` and `{:width N}`
- `{:position X,Y}` where each coordinate fits a signed 16-bit integer
- `{:icon NAME}` for the documented dynamic controller icons and for the icons of
  items, abilities, gems, ranks and buttons
- `{:chardelay XX XX}` for the wait after each letter
- `{:unkXX VALUES}` for a command without a name, with exactly the bytes that it needs
- `{:unk XX}` for one hexadecimal encoded byte; complete raw control commands
  are accepted only when the final message framing validates exactly

Japanese system text supports the independently verified single-byte glyphs
and the four populated double-byte character tables. Prefix bytes `0x19` to
`0x1f` consume their following table index while parsing, including index zero.
Unknown glyphs, placeholder table cells and unknown icon names remain fail-closed. Dynamic controller icons are preferred
for the PC release because they follow the active input device.

## Safety limits

- decoded message list: 64 MiB
- one YAML patch: 4 MiB
- messages in one list: 262,144
- entries in one patch: 65,536

Parsing, patching and rebuilding poll cancellation. The caller receives a new
buffer; the original input is never mutated.
