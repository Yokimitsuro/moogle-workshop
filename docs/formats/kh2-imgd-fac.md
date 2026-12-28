# KH2 IMGD, IMGZ and FAC images

Moogle Workshop implements the public KH2 `IMGD`, `IMGZ` multi-image and `FAC`
image-group layouts independently. The implementation does not load or invoke
another mod manager.

## Interoperability evidence

The binary field layout, pixel-format identifiers, palette permutation, PS2
alpha range, page swizzle and FAC alignment were checked against the public
format behavior in the OpenKH repository:

- [`Imgd.cs`](https://github.com/OpenKH/OpenKh/blob/master/OpenKh.Kh2/Imgd.cs)
- [`Imgd.Create.cs`](https://github.com/OpenKH/OpenKh/blob/master/OpenKh.Kh2/Imgd.Create.cs)
- [`Imgz.cs`](https://github.com/OpenKH/OpenKh/blob/master/OpenKh.Kh2/Imgz.cs)
- [`PatcherProcessor.cs`](https://github.com/OpenKH/OpenKh/blob/master/OpenKh.Patcher/PatcherProcessor.cs)

These links are specifications and behavioral evidence only. The Rust encoder
and its bounds, validation, error model and tests are original to this project.

## Supported import recipes

`method: imd` and `method: imgd` accept exactly one PNG or IMGD source.
`method: fac` accepts one or more such sources in declared order. They work at
the manifest root and inside a supported BAR recipe. `isSwizzled` is accepted
only on an image source. A legacy image source may also declare `highdef`; PC
imports prefer that path over the console-sized `name` fallback and package
only the selected source.

`method: imz` and `method: imgz` patch an existing IMGZ container. Each source
may declare `index`; following sources without an index continue sequentially.
The established manifest schema serializes an omitted index as zero, so an
explicit zero also continues at the current cursor. A positive index moves the
cursor before that image is patched.
Recipes work at the manifest root and inside a supported BAR recipe. Every PNG
is compiled to immutable IMGD package content before installation. A nested
legacy recipe uses the published `type: Imgz` selector identity (29); it is not
mislabelled as a generic binary entry.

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

## IMGZ safety boundary

The reader requires the `IMGZ` signature, version `0x100`, a bounded directory,
non-overlapping in-range entries and a valid IMGD payload in every entry.
Untouched entries are preserved byte-for-byte. Existing indices may be replaced
and the exact next index may be appended; duplicate selectors and sparse appends
are rejected. Input and output are bounded to 512 MiB and 65,536 images.

Rebuilding is cooperative-cancellation aware and occurs only in application-owned
staging. Invalid input, cancellation or an unsupported action fails before the
transaction can modify the installation. IMGZ recipes support only positional
IMGD replacements; named selectors and nested actions never degrade to a partial
copy.
