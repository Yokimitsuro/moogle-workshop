# KH2 attack-parameter table

Status: independently implemented bounded `atkp` list patch.

## Sources and scope

The field layout and public YAML names are derived from the published KH2 `00battle.bin`
specification and the public `atkp` listpatch example. The implementation was written
independently and is verified with synthetic fixtures owned by this project.

Moogle Workshop accepts this table only at the exact type-2 `atkp` entry of
`00battle.bin` for KH2. A different target, selector, game, or nesting route is
rejected before staging.

## Binary layout

All integers are little-endian. The file starts with an eight-byte header:

| Offset | Type | Meaning |
| ---: | --- | --- |
| 0 | `u32` | File type; must be `6` |
| 4 | `u32` | Record count |

Exactly `count` 48-byte records follow. The table of the PC version has text after them,
which is kept.

| Offset | Type | YAML field |
| ---: | --- | --- |
| 0 | `u16` | `SubId` |
| 2 | `u16` | `Id` |
| 4 | `u8` | `Type` |
| 5 | `u8` | `CriticalAdjust` |
| 6 | `u16` | `Power` |
| 8 | `u8` | `Team` |
| 9 | `u8` | `Element` |
| 10 | `u8` | `EnemyReaction` |
| 11 | `u8` | `EffectOnHit` |
| 12 | `i16` | `KnockbackStrength1` |
| 14 | `i16` | `KnockbackStrength2` |
| 16 | `i16` | `Unknown` |
| 18 | `u8` bit mask | `Flags` |
| 19 | `u8` | `RefactSelf` |
| 20 | `u8` | `RefactOther` |
| 21 | `u8` | `ReflectedMotion` |
| 22 | `i16` | `ReflectHitBack` |
| 24 | `i32` | `ReflectAction` |
| 28 | `i32` | `ReflectHitSound` |
| 32 | `u16` | `ReflectRC` |
| 34 | `u8` | `ReflectRange` |
| 35 | `i8` | `ReflectAngle` |
| 36 | `u8` | `DamageEffect` |
| 37 | `u8` | `Switch` |
| 38 | `u16` | `Interval` |
| 40 | `u8` | `FloorCheck` |
| 41 | `u8` | `DriveDrain` |
| 42 | `u8` | `RevengeDamage` |
| 43 | `u8` | `AttackTrReaction` |
| 44 | `u8` | `ComboGroup` |
| 45 | `u8` | `RandomEffect` |
| 46 | `u8` bit mask | `Kind` |
| 47 | `u8` | `HpDrain` |

`Type` is limited to `0..=6`, `CriticalAdjust` and both `Refact` fields to
`0..=2`, and `AttackTrReaction` to `0..=3`. `Flags` accepts only the six
documented bits: `BGHit`, `LimitPAX`, `Land`, `CapturePAX`, `ThankYou`, and
`KillBoss`. `Kind` accepts `ComboFinisher`, `AirComboFinisher`, and
`ReactionCommand`. Masks may be a number, a comma- or pipe-separated string,
or a YAML string list; undocumented bits fail closed.

These fields can also use names, whose numbers go from 0 in this order:

- `Type`: `NormalAttack`, `PierceArmor`, `Guard`, `SGuard`, `Special`, `Cure`, `CCure`
- `RefactSelf` and `RefactOther`: `Reflect`, `Guard`, `Nothing`
- `AttackTrReaction`: `Attack`, `Charge`, `Crash`, `Wall`

`ReflectedHitBack` and `HPDrain` are other spellings of `ReflectHitBack` and `HpDrain`.

## Patch semantics

The YAML root is a non-empty sequence. `(Id, SubId)` is the record identity:

```yaml
- Id: 10
  SubId: 3
  Power: 25
  Flags: BGHit, KillBoss
  Kind: [ComboFinisher, ReactionCommand]
```

Existing records may declare any non-empty subset of fields. Their position and
all omitted bytes remain unchanged. A new identity must declare every field and
is appended in deterministic `(Id, SubId)` order.

The game repeats some identities with another `Switch`. The record with the same `Switch`
is changed, or the first one. If a patch repeats a record, its last values are used.

Multiple profile operations compose from low to high priority. A later patch
overrides only its declared fields.

## Safety and transaction behavior

- The table and YAML use the shared bounded list-patch byte and entry limits.
- Length arithmetic is checked before allocating output.
- Unknown YAML fields, invalid numeric ranges, unknown mask names, and
  undocumented mask bits are rejected.
- Cancellation is checked before parsing, while indexing and validating, while
  applying records, and before returning output.
- The adapter rebuilds the affected BAR and HED/PKG output in transaction-owned
  staging. The installed files remain unchanged until validation, backup, and
  journaled commit complete.
- Rollback restores the exact original HED and PKG bytes.
