# KH2 IMGD and FAC images

Moogle Workshop implements the public KH2 `IMGD` image and `FAC` image-group
layouts independently. The implementation does not load or invoke another mod
manager.

## Interoperability evidence

The binary field layout, pixel-format identifiers, palette permutation, PS2
alpha range, page swizzle and FAC alignment were checked against the public
format behavior in the OpenKH repository:

- [`Imgd.cs`](https://github.com/OpenKH/OpenKh/blob/master/OpenKh.Kh2/Imgd.cs)
- [`Imgd.Create.cs`](https://github.com/OpenKH/OpenKh/blob/master/OpenKh.Kh2/Imgd.Create.cs)
- [`PatcherProcessor.cs`](https://github.com/OpenKH/OpenKh/blob/master/OpenKh.Patcher/PatcherProcessor.cs)

These links are specifications and behavioral evidence only. The Rust encoder
and its bounds, validation, error model and tests are original to this project.

## Supported import recipes

`method: imd` and `method: imgd` accept exactly one PNG or IMGD source.
`method: fac` accepts one or more such sources in declared order. They work at
the manifest root and inside a supported BAR recipe. `isSwizzled` is accepted
only on an image source.

PNG input is limited to non-interlaced indexed 4-bit, indexed 8-bit, RGB8 and
RGBA8 layouts. RGB8 is made opaque. Indexed palettes are padded to their native
16- or 256-color size, converted to the PS2 alpha range and reordered where the
8-bit format requires it. Swizzled indexed images must use complete PS2 page
dimensions: multiples of 128 by 128 for 4-bit data and 128 by 64 for 8-bit
data. Existing IMGD input is structurally validated and preserved byte-for-byte.

FAC output stores each complete IMGD in source order and pads every entry to a
`0x800` boundary. Source decoding is bounded to 64 MiB per image and FAC output
to 512 MiB. Invalid dimensions, offsets, lengths, palette sizes, pixel formats,
PNG layouts or swizzle dimensions fail before a package is created.

The importer compiles these recipes to immutable, hashed package payloads.
Installation therefore uses the existing transactional replacement path and
does not decode images while modifying the game.

## Deliberate boundary

`method: imz` and `method: imgz` patch an existing multi-image container by
index. They remain unsupported until a typed, transactional base-asset recipe
can preserve untouched images and reject ambiguous index gaps. They never fall
back to a partial copy.
