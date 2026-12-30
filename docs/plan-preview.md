# Patch plan preview

The reusable `moogle-profile-planner` service bridges validated local profiles and
the game-independent planner. It does not inspect or write a game installation.

Preview generation is an explicit user action. The service:

1. resolves dependencies, declared conflicts, versions, and cycles;
2. returns without opening package files when resolution is blocked;
3. reopens every enabled `.khmod` under the standard resource limits;
4. streams and verifies every declared payload size and SHA-256 digest;
5. rejects package metadata that no longer matches its imported library record;
6. loads only the selected variant's declarative operations; and
7. composes them using dependency-aware effective precedence.

The planner rejects more than 100,000 operations before flattening a plan.
Cross-mod target collisions retain plan precedence and are disclosed to the UI;
the manager does not silently decide that a collision is safe.

The desktop DTO exposes operation totals, conservative staging bytes, verified
package count, actions, logical targets, payload paths, sizes, and collisions.
At most the first 200 operations and first 200 collisions are transferred for
one rendered report, with truncation flags and full totals shown to the user.

## Mods that change the same files

A profile with several enabled mods also says, under each mod, which other mod wins and
in how many files. `profile_clashes` reads only the list of changes of each package, not
its files, and runs after the profile is saved, so it never delays a change.

It is a clash only when something is lost. Two equal files, two patches of the same table
and two changes in different entries of one archive are not a clash. KH3 and 0.2 PAK
files, and the mod folders of the ports, have no list of the game files that they change,
so their clashes are not shown.

## Limits of the preview

This milestone creates a logical preview with an internal ephemeral installation
identity. It is deliberately marked non-installable. A later adapter milestone
must bind a newly generated plan to one validated installation and supported
build before staging is permitted. No preview command has game-write authority.
