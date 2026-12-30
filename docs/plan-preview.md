# What a profile changes

Each profile has a closed section with the list of changes that its mods make. It is only
for information: nobody needs to open it to play, and it never changes the game.

## The list of changes

The work starts when the player opens the section. `moogle-profile-planner`:

1. resolves dependencies, declared conflicts, versions, and cycles;
2. stops without opening any package when the profile cannot be resolved;
3. opens every enabled `.khmod` and checks the size and SHA-256 of its files;
4. rejects a package that is not the one that was added to the library;
5. reads the changes of the chosen variant and options; and
6. puts them in order, with the dependencies first.

A plan has 100,000 changes at most. The interface shows them in pages of 100, together
with the mods that change the same file.

The application keeps the last four lists in memory (64 MiB in total), so moving between
pages does not read the packages again. A page is asked for with the identifier of its
list. When the profile changes, its list is thrown away and late answers are ignored.

## Mods that change the same files

A profile with several enabled mods also says, under each mod, which other mod wins and
in how many files. `profile_clashes` reads only the list of changes of each package, not
its files, and runs after the profile is saved, so it never delays a change.

It is a clash only when something is lost. Two equal files, two patches of the same table
and two changes in different entries of one archive are not a clash. The PAK files of KH3
and 0.2, and the mod folders of 358/2 Days, have no list of the game files that they
change, so their clashes are not shown. The mods of coded and Melody of Memory do.
