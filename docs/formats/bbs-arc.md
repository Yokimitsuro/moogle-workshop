# BBS ARC containers

Moogle Workshop implements the inner Birth by Sleep ARC container independently
from public format behavior. This is not the outer PSP `BBS*.DAT` format.

## Bounded layout

The reader accepts a 16-byte header containing `ARC\0`, version 1, an unsigned
16-bit entry count and eight reserved zero bytes. Each directory record is 32
bytes: a link pointer, data offset, data length, reserved word and a fixed
16-byte name. Names contain 1 to 16 printable ASCII bytes and cannot contain path
separators. Entry data begins at a 16-byte-aligned offset.

The complete directory must fit inside the declared container bound. Every data
range must be aligned, in range and non-overlapping. Reserved fields, duplicate
names, ambiguous records and malformed link/data combinations are rejected.

## Rebuilding

Recipes select entries by exact name. An existing data entry can be replaced;
a missing name is appended after all existing records. Existing directory order,
linked entries and untouched payload bytes are preserved. Linked entries cannot
be replaced because the link target semantics are not yet independently
verified.

Rebuilding is copy-on-write into a new staging file. Input payload size and
SHA-256 are checked before use, output writes observe cancellation, partial
outputs are removed on failure and the completed archive is parsed again before
it can enter an HED/PKG transaction. Nested ARC recipes are materialized from the
innermost container outward with the package-wide depth, entry and payload
budgets.

## Installation boundary

The experimental BBS PC adapter searches only the selected
`bbs_{first..fourth}` partition. It decodes the existing asset through the bounded
PC HED/PKG reader, rebuilds the ARC outside the game directory, verifies the
staged package and commits it with the journaled installer. Approved direct Lua
scripts use the separately consented runtime and the same transaction. Any
unsupported native target, malformed base archive, unknown partition or failed
digest blocks the complete profile before game files are changed.

Synthetic tests cover reading, replacement, append, nested recipes, preserved
links and payloads, duplicate and malformed input rejection, cancellation cleanup,
transactional installation, installed-output verification and exact rollback.
This evidence does not establish support for a retail build.

Public behavioral references:

- [OpenKH BBS ARC reader and writer](https://github.com/OpenKH/OpenKh/blob/master/OpenKh.Bbs/Arc.cs)
- [OpenKH BBS ARC tests](https://github.com/OpenKH/OpenKh/blob/master/OpenKh.Tests/Bbs/ArcTests.cs)
- [OpenKH patch recipe dispatcher](https://github.com/OpenKH/OpenKh/blob/master/OpenKh.Patcher/PatcherProcessor.cs)
