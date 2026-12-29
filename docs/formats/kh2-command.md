# KH2 command table

The legacy `cmd` list patch targets the `cmd` list entry in `03system.bin`.
Moogle Workshop implements the documented type-2 header followed by fixed
48-byte records. Each record is selected by its unsigned 16-bit `Id`.

The YAML source is a sequence of command records. Fields other than `Id` are
optional: an existing record keeps every undeclared byte, while a new ID is
appended in source order with zero defaults. Duplicate IDs, unknown fields,
out-of-range integers, non-finite floats, malformed base tables and unknown flag
names reject the complete profile before staging.

`Flags` accepts an unsigned 32-bit value, a list of documented names, or a
comma-separated string such as `Cursor, InBattleOnly`. The implementation maps
only documented flag bits and does not infer unknown values.

`Icon`, `Camera`, `Receiver`, and `Action` accept a number or its documented name.

Native packages use `table = "kh2_command"`. The game adapter accepts this
recipe only for the exact type-2 `cmd` BAR entry in `03system.bin`. Multiple
patches compose from low to high profile priority and installation remains
journaled and recoverable through the normal package transaction.

Limits are shared with the other list patchers: 8 MiB for the base table, 1 MiB
per YAML patch and 4,096 patch records. Cancellation is checked while validating
and applying records. The parser never modifies the input buffer.
