# Per-game profile selection and launch

Library game cards offer only profiles matching the individual game, product and
edition. Selection is remembered per game in local UI preferences. Explicitly
choosing no profile is preserved; removing a remembered profile does not silently
substitute another. Names come from current profile metadata, so renames appear
without resetting the choice. On initial load the legacy active profile seeds a
missing per-game choice, without overwriting an explicit choice of no profile.

The Library selector and the Active badge in Profiles both read the same per-game
choice map. Several games may have active profiles simultaneously, and clearing one
does not affect the others. A new profile becomes the chosen one for its game.

Profiles also have a Play action. It stays on the Profiles screen and uses the
same validated individual-game executable path as Library, never a collection
launcher. A missing or incompatible installation disables this action. Melody of Memory
only starts from its store, so Epic or Heroic opens it.

## Leaving a game

Leaving a game from its own menu opens `WaitTitleProject.exe`, a loading screen,
and ends the game with exit code 256. Steam's starter program would then open the
collection launcher, which closes that screen. Games started here have neither, so
a helper process waits for the game to end and closes the loading screen of that
folder. It leaves the screen alone while a launcher or another game of the same
folder is running, and it keeps working if Moogle Workshop is closed meanwhile.

The same helper gives the saves of the player back when the profile has
[its own](profile-saves.md).

## Library and Play

The library can show only one collection. This filter never changes the profile of a game.

Play uses the same preparation in Library and in Profiles. Changes in a profile are only
saved; the game changes when Play is pressed. See
[how Play prepares a profile](profile-play-workflow.md). Playing without a profile, or with
every mod off, puts the original files back. Mods that were installed by hand belong to the
player and are not removed.

A profile with something that is not supported does not start: the application says why,
and no mod is left out in silence. If the preparation fails or is cancelled, the game does
not start either. An interrupted one is repaired in Settings.

The picker is a compact trigger with a fixed-position, portal-rendered menu; it
does not resize game cards and opens above the trigger near the viewport bottom.
App-owned buttons work with controller input. B/Escape closes the menu or an idle
preparation dialog, restoring focus. Controller navigation stays inside the open menu
or preparation dialog and retains foreground gating. The preparation dialog
cannot close during writes; cancellation waits for a consistent state.
Clicking outside dismisses the
menu. Scroll/resize closes it rather than leaving it detached from its game.
