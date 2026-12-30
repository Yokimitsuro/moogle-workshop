# Import operations and cancellation

Adding a mod only changes the library. The game changes when it is played.

The same desktop executable has a hidden helper mode, selected before Tauri is
constructed. It is not a second shipped application. Windows children use
CREATE_NO_WINDOW. Git, downloads, packaging and verification execute there, not
under the pending-review mutex or on the native UI thread.

Protocol: bounded JSON request on stdin, JSON-lines progress/result on stdout.
Progress is throttled and tagged with an operation ID. Phases use measured object,
file or byte counts, or an indeterminate bar when a total is unavailable. Git
does not announce the size of a download, only its number of objects: the
`receiving` phase reports the bytes received and a total estimated from the share
of objects, and the interface shows only the percentage of that estimate. Phase
percentages are not fabricated overall completion percentages. The frontend
subscribes before invoking and unsubscribes in finally; stale IDs are ignored.

## The game of a mod

`sourceGames.ts` decides what to ask:

- Nothing, when the `mod.yml` says the game.
- One game, when it does not. A mod of the catalog already has the one of its topic marked.
- One or more, when the mod works in several: the `.days` files, which are for the PC port
  and for the DS version, and the collections. The ones that the player has are marked. A
  link of a `.days` does not ask when the player has only one of the two.

## Ownership and publication

- One active operation, short registration lock; cancellation uses an atomic flag.
- The parent owns a per-operation temporary directory. It kills and reaps the
  helper before cleaning temporary files on cancellation, errors or completion.
- A successfully reviewed checkout is retained until it is imported. Cancelling
  packaging leaves that review available for retry, with no repeated clone.
- A selected legacy ZIP is hashed, structurally validated, and extracted only
  inside the parent-owned operation directory. Its reviewed checkout follows
  the same import and publication boundary as a Git checkout.
- Helpers never save library metadata or modify games.
- The parent streams a verified output into a temporary file at its destination,
  rechecks SHA-256, and only then enters the final publication boundary.
- Cancellation and commit use mutually exclusive atomic transitions. Once the
  short final save begins, Cancel is disabled and a late cancellation is rejected.
  The UI must never report cancellation after an import was committed.
- Final paths include a unique operation ID and use persist_noclobber.
- A library-save failure removes only the new artifact, never earlier packages.
  Library/profile mutations share a short write mutex to avoid lost updates.
- After a successful save, the library's own copy in `packages` is deleted when no entry
  uses it any more: when the same release is imported again, or when the mod is deleted
  from the library. The file the user picked is outside that folder and is never touched.
- A local `.khmod` is copied into the operation directory and that copy is verified
  and published to the library like a download. The original file is only read:
  moving or deleting it later does not affect the library.
- A rejected or cancelled legacy ZIP leaves neither an extracted checkout nor a
  partially converted package in the library.

External formats without an adapter still go to quarantine, not the game.
The directory of a package is read once, and not again for each file.

## Limits

Workers have a two-hour import deadline; Lua syntax checks have ten seconds.
Cancellation does not wait for a network timeout: the supervisor terminates the
child while DNS, TLS or reads are blocked. Cleanup time depends on the filesystem.
Unexpected OS termination of the parent is not a transactional cancellation and
may leave temporary directories; no game/library writes occur in child processes.
