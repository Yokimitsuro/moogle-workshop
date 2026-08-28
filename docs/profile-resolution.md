# Profile resolution

The game-independent `khmm-profile-resolver` validates one profile before any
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
are ordered by user priority, immutable package identity, and mod ID. A cyclic
report remains deterministic for display, but cannot proceed to planning.

The resolver reads only validated in-memory library state. It has no game,
store, operating-system, desktop, network, archive, or filesystem dependency.
