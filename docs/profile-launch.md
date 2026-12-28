# Per-game profile selection and launch

Library game cards offer only profiles matching the individual game, product and
edition. Selection is remembered per game in local UI preferences. Explicitly
choosing no profile is preserved; removing a remembered profile does not silently
substitute another. Names come from current profile metadata, so renames appear
without resetting the choice. On initial load the legacy active profile seeds a
missing per-game choice, without overwriting an explicit choice of no profile.

The Library selector and the Active badge in Profiles both read the same per-game
choice map. Several games may have active profiles simultaneously. Clearing KH I
does not affect KH II. The backend's single legacy active profile now serves only
as the current editor/preview context in the UI, labelled "Profile being edited";
changing that editor context does not change launch choices. Newly created profiles
become the chosen launch profile for their own game. Preferences remain local UI
metadata, not an assertion about applied mods.

Profiles also have a Play action. It stays on the Profiles screen and uses the
same validated individual-game executable path as Library, never a collection
launcher. A missing or incompatible installation disables this action.

## Leaving a game

Leaving a game from its own menu opens `WaitTitleProject.exe`, a loading screen,
and ends the game with exit code 256. Steam's starter program would then open the
collection launcher, which closes that screen. Games started here have neither, so
a helper process waits for the game to end and closes the loading screen of that
folder. It leaves the screen alone while a launcher or another game of the same
folder is running, and it keeps working if Moogle Workshop is closed meanwhile.

## Current limitation

The library has a compact heading and collection filters. Settings' "View games"
opens only that collection, including unconfigured games; the sidebar Library
button resets to all games. This navigation filter never changes the per-game
profile choices or the separate mods/profiles game filter. The controller can
select the collection buttons; returning from another view preserves the filter.

Play uses one native preparation-and-launch job for both Library and Profiles.
Enable/disable/order edits save the desired selection; they do not write while
the user edits. Play verifies packages and synchronizes that selection first.
Unchanged KH1 snapshots are hash-verified, not rebuilt. Changed selections restore
the preceding owned snapshot, then apply a fresh plan. No profile or all mods
disabled restores Moogle Workshop's KH1 changes before launch. Manually installed
mods are not owned by this manager and are not removed.

This remains the [experimental KH1 remastered installer](desktop-installation.md),
not all-game mod support. Unsupported game profiles, Lua and structured recipes
block launch rather than silently dropping mods. A failed/cancelled preparation
does not launch. After commit, cancellation can stop launch but does not undo
that completed snapshot. Interrupted jobs require recovery from Settings.
Steam can remain open when its installation metadata is recognized as idle.

The picker is a compact trigger with a fixed-position, portal-rendered menu; it
does not resize game cards and opens above the trigger near the viewport bottom.
App-owned buttons work with controller input. B/Escape closes the menu or an idle
preparation dialog, restoring focus. Controller navigation stays inside the open menu
or preparation dialog and retains foreground gating. The preparation dialog
cannot close during writes; cancellation waits for a consistent state.
Clicking outside dismisses the
menu. Scroll/resize closes it rather than leaving it detached from its game.

Unit cases are authored in `gameProfiles.test.ts`; translations are covered by the
existing catalog checks. Tests and native builds were not run for this change,
following the user's on-demand verification policy.
