# Desktop profile installation

Play now prepares the selected supported PC profile automatically. The routine
Install / restore button has been removed from profile cards. Recovery remains
in Settings, as **Restore originals** on the card of every validated collection,
and does not require a surviving profile or source package.
See [automatic preparation](profile-play-workflow.md) for the current flow.

This remains experimental. It handles existing KH1, Re:Chain of Memories, KH2, BBS and Dream Drop Distance complete base assets
and remastered assets in `Image/<language>`. A bounded native BAR recipe tree
with direct copy, treasure-list, and international system-message leaves is
executable when its base or existing remastered section uses plaintext, encoded,
or encoded-zlib storage. The
BAR is decoded and reconstructed only in staging; cancellation, invalid selectors,
unsupported storage, or verification failures remove the partial stage and leave
the installation untouched. No real-game play cycle has been validated and this
is not full legacy-recipe compatibility. Approved
direct KH1, Re:Chain of Memories, KH2, BBS and Dream Drop Distance Lua scripts can use the optional
[native runtime integration](lua-backend-integration.md). Direct one-level DLL
plugins can reuse an existing validated Panacea installation with separate
consent and transactional settings restoration. Required direct copy/add targets
absent from the native indexes can use bounded manager-owned Panacea data overlays;
they share the same transaction and require an existing validated Panacea
installation. A missing root BAR can also use that overlay only when its complete
recipe can be materialized and verified before restoration; recipes requiring an
unavailable entry remain blocked. Other native code, deleted assets, over-limit or invalid nested archives, and unimplemented structured
methods block the whole profile. Store-restricted variants are rejected until
store evidence is bound;
build-restricted variants must match the observed adapter fingerprint.

## Workflow

1. Select a profile and enable, disable or reorder mods.
2. Keep the game closed and game updates/verification stopped. Steam may remain open.
3. Press Play in Library or Profiles. Pending changes are reconciled automatically.
4. Wait for verification, staging, backup and replacement if needed. Preparation
   is shown as one continuous indeterminate phase instead of restarting a
   misleading percentage for every container. Once transaction work is known,
   the bar reports cumulative bytes and files across the complete transaction.
5. The game starts only after preparation succeeds. An unchanged snapshot is
   verified without rebuilding. Errors/cancellation do not launch the game.
6. No profile or all mods disabled restores owned changes for that installation
   before playing. Changing another game's profile never removes the current snapshot.

Normal cancellation is cooperative, including inside package verification and
container streams. Cancellation during replacement invokes rollback. Rollback
progress is reported and cannot itself be cancelled. Closing the native window
is prevented while this job runs. Unexpected termination can still occur:
incomplete journals block subsequent game launch and remain recoverable from
Settings. Unknown external file changes block restoration rather than being
overwritten. Backups are retained, including after restoration; no pruning yet.

The transaction workspace's validated owner marker preserves the installation
identity across restarts. Checking status does not create any files or workspace.
Status checks and installations share one lock file per workspace. Opening a
locked workspace waits up to two seconds, because the application checks several
things at once at start, and then reports the installation as busy.
Committed/incomplete journals are the source of truth, independent of profile
selection metadata. An installed snapshot is not changed by editing its profile.
The UI does not claim that an Active selection is the installed snapshot.

Windows and Linux can change the game: a fixed system process listing requires
games to be closed. Steam is checked through its installation manifest rather
than blanket client-process blocking. The Epic launcher blocks an installation
unless that Steam manifest proves that Steam owns it.
These checks repeat before commit and replacements. They are cooperative gates,
not exclusion against another program starting at an arbitrary instant.
Keep updates stopped for the whole operation. On macOS writes remain gated.
Linux has not been validated with real games yet; see
[Steam Deck validation](steam-deck-validation.md).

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

The standalone debug command builds the frontend before Tauri and verifies that
the resulting executable contains the embedded `index.html` and hashed Vite
entry asset before publishing it under `target/debug`. Development mode uses an
isolated Cargo target directory, so stopping its local Vite server cannot leave
the published debug executable pointing at `localhost`.

## Verification

Native synthetic integration cases exercise profile resolution, package
verification, apply/restore, stable ownership on reapply, recovery without a
profile, interrupted commits blocking launch, cancellation, unsupported scripts,
store/build restrictions, and process-start rejection before/during commit.
Frontend tests cover apply/recovery enablement and seven-language catalog parity.
A successful synthetic cycle is not proof that a real game renders/plays a mod.

Previous explicit-workflow checks (before automatic Play): 77 scoped Rust tests
and 82 frontend tests passed. Strict
Clippy and the frontend production build passed. A standalone debug Tauri
executable was built with embedded UI, without generating a release or installer.
Browser automation could not initialize, so this dialog has not been visually
verified in this turn. No real game files were modified.
