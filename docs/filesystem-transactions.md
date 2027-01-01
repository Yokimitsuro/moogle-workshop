# Filesystem installation and recovery

Status: experimental core, tested on Windows, Linux and macOS with invented
temporary installations. The experimental [PC adapter](pc-adapter.md)
now calls it with structurally validated HED/PKG snapshots. Desktop installation
commands now use this core, including preparation from Play.
This is real filesystem installation/rollback code, not only a state model.
It does not make any Kingdom Hearts build supported.

## Entry points

`moogle_transaction::FileInstaller::open(root, installation_id)` opens an
existing, explicit installation root and holds an exclusive OS file lock until
dropped. The installation ID must be stable across application restarts.
Another manager instance receives `Busy`; a crashed process releases its lock.
An existing workspace with a different owner ID is never reused or overwritten.

`install(plan, build, validator, observer)` accepts a game-bound plan and a
`StagedBuild` produced by an adapter. The build must match the plan ID, and the
plan must match the installation ID. Adapter output must be in a separate
directory outside the installation. The engine copies it into an owned snapshot
and invokes the adapter's structural validator on that snapshot. The callback
is required: passing a no-op validator is only appropriate for synthetic tests,
not for production game containers.

`transactions()` lists bounded, identity-checked journals. `recover()` rolls
back interrupted operations; it preserves successfully committed profiles.
`rollback(id, observer)` explicitly restores an installed transaction. A second
install is blocked until the preceding one is restored; nested profile stacks
and incremental profile switching are deliberately not supported yet.
`prune_rolled_back()` reclaims snapshots and backups only after rollback has
durably reached `RolledBack`; a new install invokes it before disk-space checks.

## Files written

Only explicit destinations and the workspaces under the installation root may be written:
`.moogle-workshop-transactions/` for the mods, `.moogle-workshop-video-transactions/` for the videos of
the HD collections, `.moogle-workshop-tool-transactions/` for KHMelonMix, and
`.moogle-workshop-asset-transactions/` for its textures. A workspace contains an owner marker,
persistent lock file, and UUID-named transaction directories. Each transaction has `journal.json`,
`staged/`, `backups/`, and `working/` directories. Snapshot, backup and working files stay on the
installation filesystem. Interrupted copies never leave randomly named files beside game content.

Initialization and initial journals are published from temporary directories;
an interrupted initialization cannot be mistaken for a usable transaction.
Abandoned initialization directories never contain changed game files.

The scope is regular-file replacement/addition. Replacement parents must already
exist; additions can introduce bounded parent directories, recorded as write-ahead
intent before the Committing state creates them. Recovery tolerates parents not
yet created and removes recorded directories only when empty, never recursively.
Preexisting directories and unrelated new contents are preserved. As with file
publication, this relies on excluding concurrent game/updater mutations, not on
protection from malicious same-user path swaps. Rollback removes only newly added
files whose current hashes still match. Original files are never patched in place.

## Lifecycle

1. **Planned:** validate paths, current hashes, resource limits and available
   space; durably record every intended target and recovery mapping.
2. **Staged:** stream and verify independent copies of adapter output.
3. **Validated:** the adapter validates the snapshot; hashes are checked again.
4. **BackedUp:** keep and verify every original before changing any target. The backup is
   a second name (hard link) of the same file, so nothing is copied. Disks without hard
   links get a flushed copy.
5. **Committing:** persist this state before the first target replacement.
   Move each verified file from `staged/` to its target. When all of them are in place,
   verify every installed hash.
6. **Committed:** all destinations match and the committed journal is persisted.
7. **RollingBack:** persist restoration intent before restoring any destination.
   This state also makes an interrupted explicit uninstall recoverable. Each
   replacement is restored with two same-volume renames: the installed file is
   retained in `working/restore-<index>.bin`, then the verified backup is
   published at the target path. The displaced installed file is removed only
   after the restored target has been verified. Recovery recognizes either
   intermediate rename state and resumes without another full container copy.
8. **RolledBack:** original contents/existence have been restored.

After `RolledBack`, cleanup first atomically renames the UUID directory to an
ignored `.discard-<uuid>` tombstone. Deletion then accepts only the flat owned
`staged/`, `backups/`, `working/`, and `journal.json` layout and rejects links,
unexpected entries, nested directories, or excessive contents. A process exit
during deletion leaves an ignored tombstone that the next cleanup retries; it
cannot be mistaken for an interrupted game transaction.

Each journal update uses a flushed temporary file and atomic replacement.
Working files are hash-verified while copied, and their published destinations
are verified at the transaction boundary. Originals are checked again immediately
before replacement. Recovery checks all backups and current targets before making
changes. It accepts only the recorded original or installed hash; an unknown
external edit stops recovery and preserves the recovery data. A target that is
no longer there, for example because its folder was renamed, has nothing to
overwrite: its verified original is put back and missing parents are recreated.

An adapter can declare destinations that other programs legitimately rewrite
(`set_shared_files`). A **settings** file that no longer holds the installed bytes
is left as it is and the rest of the snapshot is restored. A **runtime** file that
the transaction added also stays once another program has rewritten one of those
settings, because that program may now rely on it. Everything else keeps the strict
rule above; no adapter declares game containers as shared.

Ordinary errors and cancellation automatically attempt rollback. Failure to
restore returns `RecoveryRequired` with the transaction ID and both errors;
the journal and backups remain available. Explicit removal of a committed snapshot
has a cancellable read-only preflight. After the durable `RollingBack` transition,
cancellation is ignored so restoration cannot stop halfway. Cancellation after
the committed journal is persisted is too late and returns success.

A staged change whose new and original digests are the same, and which has no staged file, is a file
that the game already has. It stays in its place and is only recorded, with its backup.

With 32 files or more, reading and copying them is shared between several threads. The
replacements are always made one by one and in order.

### Large files

A file of 8 MiB or more is not read again while its size and its modification time are exactly the ones
that it had when it was read. Moving it and giving it a second name change neither. What was read is
kept during the transaction, and saved in the journal when it commits, so starting the game and taking
a mod out do not read gigabytes. If two known files have the same size and time, they are read. A copy
is always read back at least once after it is written.

The observer receives persisted state boundaries, file-level byte progress, and
before/after replacement/restoration events. It runs synchronously, so the desktop
application calls it from a thread in the background.

## Bounds and threat model

- 16,384 targets, 64 GiB per file, 16 MiB per journal; all copy/hash I/O uses
  buffers of at most 1 MiB and checks cancellation between chunks while still read-only.
- Space preflight includes snapshot copies, backups (in case they have to be copied) and
  journal allowance. Rollback reuses the installed file and
  backup through same-volume atomic renames, so it does not require another
  full-sized restoration copy. This is a check, not a reservation against
  other processes consuming disk space; an I/O failure still triggers recovery.
- Reject absolute/escaping targets, case aliases, alternate data streams, DOS
  device names, trailing dot/space aliases, non-ASCII relative paths, links,
  Windows reparse points/junctions, and Unix nested filesystem crossings.
  Windows UNC/device roots are unsupported. Unicode target paths require a
  later explicit cross-platform alias policy; installation roots may be Unicode.
- Read-only staged outputs/destinations fail before installation. A Windows
  sharing violation during commit rolls back previous replacements.
- The application must stop the game and avoid concurrent store updates before
  installation. The cooperative manager lock does not stop Steam or a hostile
  same-user process. Static path checks and hash revalidation do not provide a
  capability-filesystem sandbox or eliminate malicious path-swap races.
- Flush files on every platform and directories on Unix. Tested guarantees cover
  **process termination**, not Windows power loss, faulty storage or network
  filesystem durability. Do not advertise power-loss safety until verified.
- Restore file contents, existence, and copied basic permissions. Exact inode,
  hard-link identity, timestamps, ACLs and alternate streams are not preserved.
- Committed and interrupted journals retain their backups and snapshots for
  exact recovery. Successfully rolled-back payloads are pruned atomically, so
  multi-GiB container copies do not accumulate. Cleanup never runs before
  original contents and existence have been verified.

## What the tests cover

The tests cancel at every step, interrupt the installation, the end and the undo, and end the
process in the middle of each phase. After every one, the original files come back. They also
cover a full disk, damaged copies and journals, files changed by another program, two
applications at once, and links that leave the folder. They run on Windows, Linux and macOS.

[Playing](desktop-installation.md) uses this engine for every game, and an interrupted
installation blocks the game until it is repaired. Lua and DLL files are part of the same
transaction.

### Selection receipts

Journals have an optional `selection_key` digest, absent for older journals.
`remember_selection` writes it only for a committed transaction.
`verify_committed` rechecks every destination without writing before the desktop reuses an unchanged
selection, as said in [large files](#large-files). Receipts never replace that check.
The key excludes random plan IDs and display names, but includes ordered verified
operations, profile identity, game/edition/language and executable digest.
If the app exits after commit but before recording the key, the next preparation
treats the selection as unknown and restores/rebuilds it safely.

## Primitive references

- [Rust file locking and synchronization](https://doc.rust-lang.org/std/fs/struct.File.html)
- [tempfile publication semantics](https://docs.rs/tempfile/latest/tempfile/struct.NamedTempFile.html#method.persist)
- [fs2 available-space query](https://docs.rs/fs2/0.4.3/fs2/fn.available_space.html)
