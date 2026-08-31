# Local search and profile-scoped preview

The top-bar search is an actual button opening an app-owned modal. Click,
Ctrl+K/Cmd+K open it; Escape or controller B closes it and restores focus.
Text search uses the seven game names/aliases, imported mod names/authors/target
games, and profile names/games. It ignores case and accent differences, accepts
Unicode and shows at most 50 matching results. There are no network requests.

Selecting a result changes the view/filter and focuses its exact card (mod ID
plus version or profile ID, not its potentially duplicated name). It does not
launch a game, activate a profile, import a mod or write library data. Other
dialogs/popovers are never replaced by the search shortcut.

The sidebar has separate pointer hover, pressed, selected-page and keyboard/
controller focus states. The development milestone banner was removed from
Settings by user request. Existing game-write and launch limitations remain
explicit; removing the banner does not unlock installation.

The global editor-profile/Generate plan block is removed. Each profile has a
collapsed advanced preview which starts resolution and package verification only
when opened. Empty profiles show that they have no enabled mods. Previews are
optional, read-only and not a prerequisite for launching the existing game.

Preview results are bound to profile ID, game/edition, mod selection/order/state
and package locations. Changes invalidate the result; stale asynchronous replies
are ignored. Errors stay in that profile, not in a global banner. Reading a
preview never marks another profile active or locks unrelated profile controls.
The real installer remains pending; these previews cannot apply mods.

All planned operations and collisions can now be browsed in independent pages
of 100. First/previous/next/last controls show both the page count and the global
item range, with stable focus for keyboard/controller navigation. Only the list
whose offset changed scrolls back to its beginning. Loading/errors do not
silently clear the last successful page.

The native app retains up to four immutable preview snapshots (64 MiB combined
allocation budget). The initial request resolves and verifies once; later page
requests read only that snapshot and never hash packages again. Every response
is bounded to 100 operations and 100 collisions with global operation numbering.
Snapshot IDs, not mutable profile IDs, identify page requests. A profile edit
invalidates its frontend result and pending page responses are ignored on unmount.
An evicted snapshot or read error offers explicit regeneration. Oversized snapshots
fail explicitly instead of silently cutting off rows. No game writes are introduced.

Synthetic pagination cases include all 3095 operations, the final partial page,
independent collision pages, empty/exact page boundaries, invalid/overflowed page
indexes and snapshot eviction. Tests remain on demand.

Unit cases are authored for search, target identities and preview invalidation.
Runtime tests/builds remain on-demand under the user's verification policy.
