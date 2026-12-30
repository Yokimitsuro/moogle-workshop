# PC HED/PKG: bounded decoding and replacement subset

Experimental independent implementation. No third-party manager source code,
extracted directories, embedded binaries, or runtime dependencies are used.

## Evidence and scope

The initial HED field layout was compared with the public author's 2021
[format observations](https://www.zenhax.com/viewtopic.php@t=15069.html).
The implementation below derives its stricter invariants from bounded, read-only
inspection of the owned Steam installation (build 15194255) on 2026-08-31.
Only original `Image/dt/kh1_*.hed` and matching `.pkg` files were inspected;
existing extracted directories were not read. Installed files may already have
third-party modifications: these observations are not a clean-retail baseline.

The storage decoder was derived independently from public API input/output
behavior. Chosen plaintext, header, and storage vectors were passed to an
existing public binary as a black-box oracle; only the resulting bytes and
success/failure behavior were observed. No implementation body was inspected.
The resulting permutation table is interoperability data, not copied code.
All committed fixtures are independently generated synthetic byte sequences.
MD5 is used ONLY for legacy filename lookup; verification uses SHA-256.
[MD5 implementation](https://docs.rs/md-5/0.11.0/md5/).

## HED directory

No global header. Each 32-byte record consists of little-endian fields:

| Offset | Size | Meaning |
|---|---|---|
| 0 | 16 | MD5 of exact base asset path bytes |
| 16 | 8 | Absolute PKG bundle offset |
| 24 | 4 | Stored bundle span, including headers and padding |
| 28 | 4 | Original/base asset decoded size |

Require unique hashes, complete records, nonoverlapping in-bounds spans and
16-byte bundle alignment. Preserve directory order, hashes and base sizes.
Zero-span records are retained as opaque index markers, including their unused
size field; they cannot be opened or targeted. An observed record in the fifth
pair has zero span and a 0xFDFDFDFD unused size field. Its remaining meaning is
unknown, so no repair or inferred payload is attempted.
Lookup never guesses a game/language from a mod's name. Exact path hashing was
confirmed against `al01.ard` in the owned `kh1_second.hed`.

## PKG bundle

16-byte header: base decoded size (u32), remastered count (u32), base storage
code (i32), and a four-byte tag. Preserve this header byte-for-byte unless the
complete base asset is replaced. The full header is also the seed for encoded
base and remastered-section storage. The shared-seed behavior was cross-checked
against public format behavior; the implementation and committed fixtures remain
independent.

Each following 48-byte remastered descriptor contains:

| Offset | Size | Meaning |
|---|---|---|
| 0 | 32 | NUL-terminated ASCII name, zero-filled tail |
| 32 | 4 | Logical offset in the decoded bundle |
| 36 | 4 | Opaque asset identifier; preserve exactly |
| 40 | 4 | Decoded payload size |
| 44 | 4 | Storage code (signed) |

Payloads occur sequentially: base first, then remastered entries in table order.
A positive storage code is the stored, padded zlib span. `-1` is an encoded,
uncompressed payload whose decoded size is rounded up to 16 for storage. `-2`
is plaintext with the same padding rule. Other negative values and zero-sized
compressed spans are unsupported. Positive spans must be 16-byte aligned.
Names and logical ranges must be unique/nonoverlapping;
this writer requires contiguous logical offsets beginning at
`16 + count*48 + base_decoded_size`. Physical payload end must match the HED span.

For `-1` and positive modes, only the first 256 stored bytes are XOR-transformed
with a repeating 16-byte mask. The mask is the XOR of eleven independently
derived 16-byte round-key blocks. Zero bytes in the 16-byte header seed are
replaced by their byte positions before expansion. Positive storage is decoded
as a bounded zlib stream after that prefix transform. Some streams have up to 15
bytes after the declared decoded length, which only fill the last 16-byte block;
the decoder leaves them out. It consumes only the indexed span, verifies SHA-256,
and rejects truncation, more excess output, invalid compression, or cancellation.

Four committed black-box golden vectors use unrelated synthetic text:

- encoded/uncompressed: 36 decoded bytes in a 48-byte stored span;
- encoded/zlib: 799 decoded bytes in a 64-byte stored span.
- remastered encoded/uncompressed: 47 decoded bytes in a 48-byte stored span;
- remastered encoded/zlib: 815 decoded bytes in an 80-byte stored span.

Changing any compressed vector's header or payload fails closed; uncompressed
storage has no embedded authentication, so callers use the returned SHA-256
when they have an expected digest.

Read-only observation: the five KH1 pairs contained 62,761 remastered descriptors;
one observed `-2` entry held a recognizable plaintext `EvMsgFM` signature and
0xCD padding. Four pairs' physical-span calculations matched every bundle; the
zero-span record in `kh1_fifth` is not a readable bundle. Unsupported bundles fail closed when targeted;
untouched bundles remain opaque copies. Do not normalize or repair them silently.

Read-only observation of the Re:Chain of Memories `dt` pair found 12,689
indexed bundles in `Recom.hed` and a 3,952,770,624-byte `Recom.pkg`. The
bounded index reader accepted the pair without extracting or rewriting it.

The 1.5+2.5 collection may also expose the shared `Theater.hed/.pkg` pair.
The adapter validates and fingerprints that pair when both files are present,
but never includes it in an unpartitioned lookup. A recipe must name the
`Theater` package explicitly; package matching is ASCII case-insensitive because
normalized legacy manifests use lowercase identifiers. A missing half of the
pair rejects the installation before staging.

Read-only observation of the Dream Drop Distance `dt` indexes found 4,080,
4,341, 4,344 and 8,679 bundles in `kh3d_first` through `kh3d_fourth`. Their
package lengths were 2,982,000,752, 1,039,329,344, 5,938,127,936 and
2,386,041,040 bytes. The bounded reader accepted all four pairs without
extracting or rewriting them.

## Rebuild contract

Existing complete base assets and existing
`remastered/<base path>/<descriptor name>` sections can be replaced. The base
path is hashed exactly; descriptor matching is exact/case-sensitive. A complete
base replacement does not decode its original: the caller supplies the entire
verified plaintext asset, the writer changes the base storage code to `-2`,
updates both decoded-size fields and recalculates every remastered logical offset.
Structured edits may first decode an existing base or remastered section through
the bounded decoder, then supply the complete verified rebuilt asset through this
same replacement path. Exact section lookup, decoding and reconstruction remain
bounded and cancellation-aware. New assets, new sections and unknown flags are never
written in a package, and fail the entire plan before installation. New files, scripts and
libraries are given to the game by [Panacea and LuaBackend](../lua-backend-integration.md)
instead. Missing or ambiguous targets are errors.

Adapter-level regression coverage includes a KH2 system-message recipe applied
to an encoded base asset and a BAR recipe applied to an encoded zlib remastered
section. Both are staged without changing the installation, installed through
the journaled pair transaction and rolled back to the exact original HED/PKG
bytes. This complements the independent encoded and compressed decoder vectors.

Write a new pair in staging: stream unchanged spans and gaps byte-for-byte,
keep an unchanged base payload in its original storage form, update remastered decoded
sizes/storage codes/logical offsets, and use `-2` for supplied plaintext
replacements. Pad replacements to 16 with 0xCD. Preserve untouched descriptor
identifiers and stored payload bytes. Update HED offsets/spans and, for a base
replacement, its decoded size; retain hash and directory order. Never write to
the original input streams.

Limits: 65,536 index entries, 4,096 sections per bundle, 64 GiB PKG, signed-32-bit
bundle, logical and replacement sizes, 200,000 cached descriptors per
build/preflight, 1 MiB copy buffers. Metadata-only
index reads do not extract or allocate payloads. Every copy has cancellation
boundaries, exact length checks and SHA-256 verification. Encoded and compressed
decoding uses 64 KiB streaming buffers and never reads outside the indexed span. Synthetic
cases cover simultaneous base/section replacement, size changes and cancellation
at every streaming boundary. Read-only inspection of an owned Steam build found
base storage codes `-1`, `-2` and aligned positive spans. A read-only decode of
an owned positive-storage system-message asset produced the expected BAR magic;
no payload was retained and no installed file was modified.

The format's staged output is not a supported game claim. A real game launch
using rebuilt packages, including Steam/Epic and each language, remains required.
