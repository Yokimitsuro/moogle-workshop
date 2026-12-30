# Safety while the game changes

[Play](profile-play-workflow.md) prepares the profile and starts the game. This page says
what protects the game while its files change. **Settings › Restore originals** puts the
original files back, also when the profile or its mods do not exist any more.

Close the game first, and do not update or verify it in the store meanwhile. If something
in the profile is not supported, nothing changes and the application says why.

Normal cancellation is cooperative, including inside package verification and
container streams. Cancellation during replacement invokes rollback. Rollback
progress is reported and cannot itself be cancelled. Closing the native window
is prevented while this job runs. Unexpected termination can still occur:
incomplete journals block subsequent game launch and remain recoverable from
Settings. Unknown external file changes block restoration rather than being
overwritten. The backups are kept while the game has mods. When the originals are back,
the backups are deleted.

The transaction workspace's validated owner marker preserves the installation
identity across restarts. Checking status does not create any files or workspace.
Status checks and installations share one lock file per workspace. Opening a
locked workspace waits up to two seconds, because the application checks several
things at once at start, and then reports the installation as busy.
Committed/incomplete journals are the source of truth, independent of profile
selection metadata. An installed snapshot is not changed by editing its profile.
The UI does not claim that an Active selection is the installed snapshot.

The list of running programs of the system is read before changing a game, and the
games must be closed. Steam is checked through its installation manifest rather
than blanket client-process blocking. The Epic launcher blocks an installation
unless that Steam manifest proves that Steam owns it. The PC ports and Melody of Memory
only need their own program closed. On a Mac, the launcher of Epic for Mac can stay open,
because it does not have these games.
These checks repeat before commit and replacements. They are cooperative gates,
not exclusion against another program starting at an arbitrary instant.
Keep updates stopped for the whole operation. Linux and macOS have not been tried
with real games yet; see [Linux and Steam Deck](steam-deck-validation.md) and
[Games on a Mac](mac.md).

Staging uses the application cache outside the game directory. A work folder left by
an interrupted preparation is deleted at the first start after 24 hours. Staging may consume
multiple gigabytes; the adapter and installer check their separate disk budgets.
Sequential package and verification streams use a 1 MiB heap buffer to reduce
system-call overhead while retaining the same hashes, cancellation points and
transactional checks.
Freshly rebuilt PC containers are hashed once while their staged digests are
recorded and structurally checked without immediately rereading the whole file.
The installer-owned snapshot is still fully hashed and structurally validated
again before the transaction is allowed to modify any game file.
The library is held against application metadata changes during installation.
No full-game extraction or third-party manager dependency is introduced.
