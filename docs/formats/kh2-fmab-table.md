# KH2 movement ability table

Moogle Workshop supports the `fmab` list stored at the exact nested route
`03system.bin -> pref (kind 1) -> fmab (kind 2)`. A package cannot route this
patch to another asset or BAR entry.

## Binary layout

The table starts with a little-endian `u32` record count followed by one
absolute little-endian `u32` pointer per record. The records immediately follow
the pointer table in index order. Every record contains these 17 little-endian
`f32` values and is therefore 68 bytes long:

1. `HighJumpHeight`
2. `AirDodgeHeight`
3. `AirDodgeSpeed`
4. `AirSlideTime`
5. `AirSlideSpeed`
6. `AirSlideBrake`
7. `AirSlideStopBrake`
8. `AirSlideInvulnerableFrames`
9. `GlideSpeed`
10. `GlideFallRatio`
11. `GlideFallHeight`
12. `GlideFallMax`
13. `GlideAcceleration`
14. `GlideStartHeight`
15. `GlideEndHeight`
16. `GlideTurnSpeed`
17. `DodgeRollInvulnerableFrames`

The reader requires the canonical contiguous pointer layout and rejects
truncated, overlapping, aliased, oversized, or trailing data.

## Patch YAML

The usual sequential form replaces records beginning at index zero:

```yaml
- HighJumpHeight: 178
  AirDodgeHeight: 86
- GlideSpeed: 12.5
```

An explicit `Entries` mapping can address individual indexes:

```yaml
Entries:
  2:
    GlideSpeed: 12.5
    DodgeRollInvulnerableFrames: 30
```

Each selected record is a complete replacement. Omitted values in that record
become `0`, matching the established manifest behavior; they are not inherited
from the original record. Later profile patches replace earlier selected
records in full. Records cannot be appended and every value must be finite.

Parsing, validation, rebuilding, staging, installation, and rollback remain
bounded and cancellation-aware. Invalid input fails before the installation is
modified.
