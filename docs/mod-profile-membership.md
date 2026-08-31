# Mod membership and library removal

- **Add to profiles** lists all compatible game/edition profiles, independently
  of the active launch profile or current editor. Add to several profiles from
  the same dialog. A profile cannot contain the same mod ID twice (even with a
  different version). Explicit additions in the desktop are enabled and appended
  at the bottom of that profile's priority order. The reusable core append API
  still defaults to disabled; enabling is an application decision.
- **Remove from profile** detaches only that profile's selection. The shared
  package, other profiles, their enabled flags and launch choices are retained.
  Remaining priority ranks are normalized without reordering other mods.
- **Delete from library** always asks for confirmation, listing all profiles
  referencing that exact release (including disabled selections). Confirming
  detaches those references and removes the library entry in a single saved
  metadata snapshot. Profiles using other releases are unaffected.

The desktop validates the exact confirmed set of profile IDs under its library
write lock. If that set has changed, it rejects the old confirmation and the UI
refreshes the warning. The core keeps the existing non-cascading removal method
safe by default; cascading removal is an explicit separate method working on a
validated candidate. Save failure does not publish a partially modified snapshot.

These operations do not apply/uninstall game mods or delete source archives.
Archives remain available to reimport; removing an entry is not cache cleanup.
Dependency issues caused by detachment are reported by the usual profile resolver.

## Simple import workflow

For a verified package with exactly one known game and one compatible variant,
import creates a game-named default profile when none exists for that game/edition,
or appends to the sole existing profile. The selection is enabled and the UI
remembers that profile for launching that game. Other games' profile choices are
untouched. Package registration and default-profile preparation share one library
save inside the import commit boundary, so cancellation before commit creates no
profile and no half-registered membership is saved.

Multiple profiles, multiple variants, unknown games or multi-game packages do not
trigger guessing. They open the existing profile-choice flow. Reimport does not
duplicate a selection, replace another version or re-enable a disabled selection.
Quarantined files do not create profiles. Enabled means included in planning;
it does not apply files, execute Lua or grant script permissions.

Every game profile now has **Add mods**, opening its own compatible imported-mod
list. It replaces the misleading Edit mods action. Current editor context is
still separate from per-game launch selection.

Core regression cases and affected-profile UI helper cases have been added.
They have not been executed; tests/builds remain on demand as requested.
