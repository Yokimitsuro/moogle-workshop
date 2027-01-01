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

These operations do not apply or uninstall anything in a game. The library deletes its own
copy of a mod when no entry uses it any more. The file that the player chose stays where it
was, and can be added again.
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
trigger guessing. They open the existing profile-choice flow. The only exception is
358/2 Days, which exists as a PC port and as a Nintendo DS game: the player chooses one
of them or both when the mod is added, and it goes to the profile of each one. Reimport does not
duplicate a selection, replace another version or re-enable a disabled selection.
A [seed of Archipelago](archipelago.md) never goes to those profiles: it gets a new one with the name
that the player chooses, with the seed at the top and the mods that it needs below. The same seed again
only shows its profile.
Quarantined files do not create profiles. Enabled means included in planning;
it does not apply files, execute Lua or grant script permissions.

Every profile has **Add mods**, with the mods of the library that fit its game.
