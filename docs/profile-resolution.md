# Profile resolution

The game-independent `moogle-profile-resolver` validates one profile before any
package content is opened or a patch plan is generated.

Resolution blocks planning when an enabled mod has:

- a required dependency that is absent or disabled;
- an enabled dependency whose semantic version does not match;
- a declared conflict with another enabled release;
- a dependency cycle.

Optional dependencies may be absent or disabled. When an optional dependency is
enabled, its version constraint still applies.

The report contains structured issues and a deterministic selection order.
Compatible dependencies precede their dependants. Otherwise, ready selections
are ordered from bottom to top (lower user precedence first), then by immutable
package identity and mod ID. Rank 0 is displayed at the top and requests highest
precedence, so it is applied last. Dependencies still precede dependants and can
override the requested order. Effective plan priorities remain ascending
application indices; they are not the UI's display ranks. A cyclic
report remains deterministic for display, but cannot proceed to planning.

The desktop profile view resolves the active profile after every relevant
change. It shows either a ready state or the concrete dependency, version,
conflict, or cycle issues that block planning. Users can move a selection one
position up/down or straight to the top/bottom; the library persists the resulting consecutive
priorities atomically. These controls change only manager-owned JSON and never
write to a game installation.

New selections append to the bottom with the lowest requested priority; ranks
are normalized without reordering older mods, even for sparse or maximal old
rank values. Existing displayed lists are not reversed by this change. Overlap
and dependency warnings remain visible; priority is not permission to bypass them.

The resolver reads only validated in-memory library state. It has no game,
store, operating-system, desktop, network, archive, or filesystem dependency.
