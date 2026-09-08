# KH2 libretto table

Status: independently specified experimental subset.

KH2 stores talk-message routing tables in world-specific `libretto-xx.bar`
assets. Moogle Workshop accepts only an exact `(kind: 2, name: xx)` BAR entry
whose two-byte name matches the world suffix in the target filename.

## Binary layout

The table uses little-endian integers. An eight-byte header contains version
`3` and a `u32` record count. Each eight-byte directory record contains
`TalkMessageId: u16`, `Type: u16`, and an absolute content offset. The first
content offset must immediately follow the directory and all offsets must be
monotonic and in range.

Each content block contains zero or more eight-byte records with
`CodeType: u16`, `Unknown: u16`, `TextId: u16`, and a reserved `u16`, followed
by a four-byte zero terminator. Existing, unedited blocks retain every byte,
including reserved values. Duplicate message IDs, unknown base types,
malformed block sizes, missing terminators, zero content codes, trailing bytes, and unsupported
versions are rejected.

## Declarative patch

```yaml
- TalkMessageId: 0x1301
  Type: 2
  Contents:
  - CodeType: 0x0001
    Unknown: 0x0001
    TextId: 0x5501
```

Existing messages keep their position; a declared message replaces its type
and complete content list. New IDs append in source order. `Type` is restricted
to the independently observed range 0 through 3. `CodeType` accepts `1` and
the documented world-map range `0x100` through `0x113`. Other values fail
closed rather than being guessed.

Patch input is limited to 1 MiB, the result to 8 MiB, and one document to 4,096
message edits with at most 4,096 content records each. Multiple profile patches
compose from low to high priority. Validation, reconstruction, and cancellation
finish in staging before installation files are replaced.

## Portable package representation

```toml
[[variants.operations]]
kind = "transform"
target = { path = "libretto-hb.bar" }

[variants.operations.recipe]
format = "bar_v1"

[[variants.operations.recipe.entries]]
selector = { by = "named", kind = 2, name = "hb" }
action = { kind = "list_patch", table = "kh2_libretto", source = "content/libretto.yml", size = 96, sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef" }
```

Root libretto actions, mismatched world names, and other selectors are rejected
before staging.
