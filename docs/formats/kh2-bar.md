# KH2 BAR: independent, bounded container implementation

Status: experimental foundation, not a game-installation adapter.

Evidence: GovanifY's first-hand format research, section “Kingdom Hearts 2
Overview”, https://govanify.com/post/re-3d-model-mdlx/ (2018-04-17, consulted
2026-08-31), and the public OpenKH BAR field and type table,
https://openkh.dev/kh2/file/type/bar.html (consulted 2026-09-08). Only published
format data and independent observation of user-owned game data are used; no
third-party manager source or runtime.

All integers below are little-endian. Offsets are relative to the beginning of
the BAR stream, not an enclosing PC package. The caller supplies the exact stream
length. Only standalone, zero-reserved, non-linked entries are currently rebuilt.

| Header offset | Width | Meaning |
|---|---|---|
| 0 | 4 | Signature: 42 41 52 01 |
| 4 | 4 | Nonnegative signed entry count |
| 8 | 4 | Reserved; must be zero |
| 12 | 4 | Motion-set type: Default (0), Player (1), or Raw (2) |

The header is followed by `count` directory records, each 16 bytes:

| Record offset | Width | Meaning |
|---|---|---|
| 0 | 2 | Content type, retained as an opaque integer |
| 2 | 2 | Duplicate/link metadata; nonzero rejected for now |
| 4 | 4 | Raw name bytes, preserved including zero padding |
| 8 | 4 | Nonnegative signed payload offset |
| 12 | 4 | Nonnegative signed payload length |

The reader validates the whole directory before opening payloads: directory and
payloads must fit the declared stream, payloads cannot overlap each other or the
directory, and signed fields cannot exceed i32::MAX. The three documented
motion-set values are accepted; unknown values fail before staging. Zero-size entries may point
to zero or anywhere between the directory end and stream end. Limits are 65,536
entries, 512 MiB per payload and 2 GiB minus one per container. Unknown content
types remain opaque; parsing their payload formats is a separate responsibility.

Legacy symbolic selectors are translated only after their numeric identity is
documented or independently observed. Every named value in the cited public BAR
type table is mapped to its published integer:

- 0–11: `Dummy`, `Binary`, `List`, `Bdx`, `Model`, `DrawOctalTree`,
  `CollisionOctalTree`, `ModelTexture`, `Dpx`, `Motion`, `Tim2`, and
  `CameraOctalTree`;
- 12–25: `AreaDataSpawn`, `AreaDataScript`, `FogColor`,
  `ColorOctalTree`, `MotionTriggers`, `Anb`, `Pax`, `MapCollision2`,
  `Motionset`, `BgObjPlacement`, `Event`, `ModelCollision`, `Imgd`, and
  `Seqd`;
- 28–34: `Layout`, `Imgz`, `AnimationMap`, `Seb`, `Wd`, `Unknown33`,
  and `IopVoice`;
- 36–48: `RawBitmap`, `MemoryCard`, `WrappedCollisionData`, `Unknown39`,
  `Unknown40`, `Unknown41`, `Minigame`, `JimiData`, `Progress`,
  `Synthesis`, `BarUnknown`, `Vibration`, and `Vag`.

The unassigned values 26, 27, and 35 have no invented symbolic names. These
mappings select opaque payloads; they do not claim to parse those payload
formats. Tests assert every symbolic identity independently of payload handling.

The replacement API selects one directory position or an exact `(type, name)`
pair. Callers may explicitly allow a missing exact named selector to append one
new unlinked entry; positional, ambiguous and duplicate selections always fail.
The PC adapter enables insertion for immutable copy leaves, independently
compiled spawnpoints, and recursively constructible named BAR recipes. A missing
nested BAR is created only in staging, with its declared Default, Player, or Raw
motion-set header. Structured patches that need an existing base never create one
implicitly. Index means directory position in this API; importing foreign
`index` selectors needs its own adapter mapping before they may be executed. A separate bounded entry reader provides an
exact selected payload to typed parsers such as the
[KH2 treasure list patcher](kh2-treasure-list.md). Replacements are bounded to
64 MiB in total; unchanged payloads stream in 64 KiB blocks. Output uses
128-byte-aligned payloads (a conservative multiple of 16; not a claim that every
resource can be relocated).

Output always uses a newly created file (`create_new`). Existing files are never
overwritten. Input is only read. Cancellation is checked during each copy block;
failure removes only that newly created output. The completed directory is read
again and compared with the planned layout. Replacement and preserved payloads
are SHA-256 checked against output. Existing input preserves its motion-set type
exactly; a newly staged BAR uses the validated type declared by its recipe. No
full-game extraction is needed.

This is an internal staged builder, not the transaction committer. The PC adapter
combines it with verified package lookup and the transaction engine for supported
typed leaves. A selected BAR payload may itself be rebuilt as another BAR. Nested
recipes are validated before staging, limited to 16 levels and 65,536 entries,
and reconstructed from the innermost archive outward. Each materialized nested
archive is limited to 64 MiB and temporary input/output files are removed after
their verified bytes have been attached to the parent recipe. Other structured
tables, payload relocation rules and live game/build validation remain separate
work.

Synthetic tests cover golden fields, replacement, including model and model
texture entries, explicit append and new container creation by type+name,
unchanged payload preservation,
cancellation/cleanup, destination protection, truncation,
bad counts/ranges/overlaps, reserved/link flags, valid and unknown motion-set
types, ambiguous names, bounded entry
reading, recursive reconstruction, nested cancellation/cleanup and limits. They
contain no game or third-party mod payloads.
