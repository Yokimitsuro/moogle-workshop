import type { FolderMod, ProfileModSummary, ProfileProduct, ProfileSummary } from "../../types";

/** The only game with a folder where the player can put mods. */
export const folderModsProduct: ProfileProduct = { id: "kh-days-port", games: ["kh-358-2-days-port"] };
export const folderModsGame = folderModsProduct.games[0];

/** Whether each mod is on in a profile. Without a choice, it is as the player left it. */
export function folderModsIn(profile: ProfileSummary, found: FolderMod[]): FolderMod[] {
  if (profile.gameId !== folderModsGame) return [];
  return found.map((mod) => ({ ...mod, enabled: profile.folderMods?.[mod.folder] ?? mod.enabled }));
}

/** A line of the list of a profile. */
export type ListedMod = { package: ProfileModSummary } | { folder: FolderMod };

/** All the mods of a profile from the top. The ones of the folder without a place go last. */
export function listedMods(profile: ProfileSummary, found: FolderMod[]): ListedMod[] {
  const packages = profile.mods.map((mod) => ({ place: mod.priority, mod: { package: mod } as ListedMod }));
  const folders = found.map((mod) => ({
    place: profile.folderOrder?.[mod.folder] ?? Number.MAX_SAFE_INTEGER, mod: { folder: mod } as ListedMod,
  }));
  return [...packages, ...folders].sort((left, right) => left.place - right.place).map(({ mod }) => mod);
}

/** All of them once, although the game is in several places: a profile knows them by their folder. */
export function allFolderMods(found: Record<string, FolderMod[]>): FolderMod[] {
  return [...new Map(Object.values(found).flat().map((mod) => [mod.folder, mod])).values()];
}

/** How the page of mods remembers which one is selected. */
export function folderModKey(folder: string): string {
  return "folder:" + folder;
}

/** The player already had mods, but no profile shows them. A deleted profile does not come back. */
export function needsFirstProfile(found: FolderMod[], profiles: ProfileSummary[], hasChosen: boolean): boolean {
  return found.length > 0 && !hasChosen && !profiles.some((profile) => profile.gameId === folderModsGame);
}
